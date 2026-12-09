# Architektur und Datenflüsse

Diese Übersicht beschreibt den aktuellen Quellcode. Die ausführliche
Modul-, Datenfluss-, Datenbank- und Testdokumentation steht in
[`../dokumentation.md`](../dokumentation.md).

## Überblick

```mermaid
flowchart TD
  subgraph UI["Presentation und Frontend-Infrastruktur"]
    App["React: src/App.tsx"]
    UIlogic["UI-Logik: Kalender, Historie, Summary, Datum, AZA, Halbtag"]
    Store["Desktop Store: src/store.ts"]
    BrowserStorage["localStorage: Web-Vorschau und Theme"]
    App --> UIlogic
    App --> Store
    App --> BrowserStorage
  end

  subgraph Tauri["Tauri Interface"]
    Commands["src-tauri/src/main.rs<br/>Commands, Dialoge, AppDatabase"]
    Diagnostics["src-tauri/src/diagnostics.rs"]
    Commands --> Diagnostics
  end

  subgraph API["API und Anwendungsfälle"]
    Api["crates/api<br/>DTOs, Validierung und Use-Case-Koordination"]
    Application["crates/application<br/>Berechnung, Ports, Requests, Settings, PDF"]
    Ports["Repository-Ports<br/>Request, Settings, Calendar, Backup, Migration"]
    Domain["crates/domain<br/>Berechnungsregeln und Statusübergänge"]
    Holidays["crates/holidays<br/>Feiertage und KMK-ICS-Parser"]
    Migration["crates/migration<br/>Vorschau, Prüfung und Import alter Dateien"]
    Application --- Ports
  end

  subgraph Persistence["Persistenz"]
    Storage["crates/storage<br/>SQLite, Transaktionen, Sicherungen, PDF-Dateien"]
    SQLite[("Urlaubstool-Datenbank")]
  end

  Store -. "Tauri invoke" .-> Commands
  App -. "Version, Berechnung und PDF invoke" .-> Commands
  Commands -->|"direkte Rust-Abhängigkeit"| Api
  Commands -->|"direkte Rust-Abhängigkeit<br/>AppDatabase, PDF-Dateien"| Storage
  Api -->|"direkte Rust-Abhängigkeit"| Application
  Api -->|"direkte Rust-Abhängigkeit"| Holidays
  Api -->|"direkte Rust-Abhängigkeit"| Migration
  Application --> Domain
  Application --> Holidays
  Holidays --> Domain
  Migration -->|"direkte Rust-Abhängigkeit"| Application
  Storage -->|"direkte Rust-Abhängigkeit;<br/>implementiert Ports"| Application
  Storage --> SQLite
```

Durchgezogene Pfeile zwischen Rust-Crates zeigen direkte Compile-Time-
Abhängigkeiten; gestrichelte Pfeile zeigen UI-Aufrufe zur Laufzeit.
`crates/api` hängt nicht von `crates/storage` ab und führt weder SQL noch
SQLite-Typen. Die API bezieht Persistenz ausschließlich über die Ports aus
`crates/application`; konkrete Implementierungen liegen in `crates/storage`.
Die Tauri-Schicht hängt weiterhin direkt von `crates/storage` ab, weil sie die
Datenbank öffnet und PDF-Dateien über die vorhandenen Storage-Helfer schreibt.
`crates/migration` verwendet zur Laufzeit Anwendungsmodelle und den
`MigrationRepository`-Port; seine konkrete Storage-Abhängigkeit ist ausschließlich
für Tests deklariert.

## Module und Zuständigkeiten

| Modul | Zuständigkeit |
|---|---|
| `src/App.tsx` | Ansichten, UI-Zustand und Zusammenspiel der Oberflächenfunktionen |
| `src/store.ts` | Tauri-Aufrufe, DTO-Abbildung, Fehlerergebnisse und Fehlerprotokoll-Aufrufe |
| `src/calendar.ts`, `history.ts`, `summary.ts`, `dates.ts`, `aza.ts`, `half-units.ts` | Deterministische Darstellung und UI-nahe Hilfslogik |
| `src/settings.ts`, `requests.ts`, `theme.ts` | Frontend-Modelle, Versionslesung und Theme |
| `src-tauri/src/main.rs` | Registrierung der Tauri-Commands, Dateidialoge, Datenbankzustand und Systemzugriffe |
| `src-tauri/src/diagnostics.rs` | Lokales, begrenztes und redigiertes Diagnoseprotokoll |
| `crates/api` | Frontend-DTOs, Validierung, gespeicherter Berechnungskontext, Statusvalidierung und Use-Case-Koordination |
| `crates/application` | Urlaubsberechnung, Kalenderdaten, Request-/Settings-/Calendar-/Backup-/Migration-Ports, Status-/Migrationsmodelle und PDF-Aufbereitung |
| `crates/domain` | Ganzzahlige Halbtagseinheiten, Tagesbewertung und gültige Statusübergänge |
| `crates/holidays` | Deutsche Feiertagsregeln sowie Validierung und Parsing des KMK-ICS-Formats |
| `crates/migration` | Erkennung, Vorschau, Datenvalidierung und Commit der Legacy-Dateien |
| `crates/storage` | SQLite-Schema und -Zugriffe, Transaktionen, Sicherungen/Wiederherstellung und PDF-Datei-Ausgabe |

Die Browser-Vorschau nutzt `localStorage` für UI-Daten. In der Tauri-App werden
Anträge und Einstellungen über den Rust-Backend-Store gespeichert. Die
Theme-Auswahl bleibt Frontend-lokal.

## Datenflüsse

### Einstellungen und Anträge

1. `App.tsx` ruft `createDesktopStore` aus `src/store.ts` auf; der Store
   übersetzt TypeScript-Eingaben in Tauri-Argumente.
2. `src-tauri/src/main.rs` stellt Commands bereit und reicht fachliche Vorgänge
   an `crates/api` weiter.
3. Die API validiert Einstellungen und Request-Daten. Beim Erstellen eines
   Antrags berechnet sie den Verbrauch mit gespeicherten Einstellungen und
   Kalenderdaten neu; weicht der Verbrauch von der Vorschau ab, wird nichts
   angelegt.
4. `crates/storage` schreibt Datensätze und zugehörige Status-/AZA-/Exportdaten
   in SQLite. Zusammengehörige Änderungen laufen in Transaktionen.

Statusänderungen werden vor dem Speichern über die Domain-Übergangstabelle
geprüft; SQLite prüft denselben Übergang nochmals innerhalb der Transaktion.
Ein erfolgreicher PDF-Export speichert zusätzlich einen Exportnachweis.
Gelöschte Anträge bleiben als Status erhalten und können nur in den vorherigen
Status wiederhergestellt werden.

### Berechnung und Feiertage

Die API ersetzt vom Frontend übermittelte fachliche Einstellungen durch den
gespeicherten Stand. `crates/application` erstellt Kalenderfakten und delegiert
die Tagesbewertung an `crates/domain`. `crates/holidays` berechnet gesetzliche
Feiertage offline; es gibt dafür keine zweite Backend-/Frontend-Berechnung.
Die Oberfläche verwendet Halbtagseinheiten zur Ein-/Ausgabe und Darstellung;
fachliche Berechnung und Validierung liegen im Backend.
Kalender und Jahresübersicht erhalten ihre fachlichen Daten ebenfalls über
Tauri-Commands.

### Schulferien (ICS)

Der Nutzer wählt lokal eine ICS-Datei aus. Das Tauri-Interface begrenzt die
Dateigröße; `crates/holidays` prüft Quelle, Events, Bundesland, reine
Ganztagesdaten sowie Start-/Enddaten. Das Ende eines ICS-Ferienzeitraums ist
exklusiv. Erst ein vollständig gültiger Import ersetzt die Ferien des
betroffenen Bundeslands in einer SQLite-Transaktion.

### PDF, Sicherung und Migration

- Die PDF-Vorlage liegt als eingebettete Ressource in
  `crates/application/assets`. Tauri öffnet den Dialog, die vorbereiteten
  `PdfRequestData` werden einmalig durch Application berechnet und von Storage
  auf einem neuen Nutzerpfad geschrieben; SQLite speichert Exportpfad und Zeit,
  nicht den PDF-Inhalt. Bei gespeicherten Anträgen berechnet die API vor dem
  Export den Antrag erneut und vergleicht ihn mit dem gespeicherten Verbrauch.
- Backups werden als neue Dateien angelegt und geprüft. Vor einer
  Wiederherstellung wird der aktuelle Datenbestand gesichert; bei einem Fehler
  wird der vorherige Stand zurückgespielt.
- Der Legacy-Import liest Quelldateien zunächst nur für eine Vorschau. Beim
  Commit werden Quelle und Datenbank gesichert, Hash und Importdaten geprüft
  und zusammengehörige Änderungen atomar geschrieben.

## Tauri-Schnittstelle

Die in `src-tauri/src/main.rs` registrierten Commands sind:

`app_version`, `calculate_vacation`, `export_vacation_pdf`, `load_state`,
`save_settings`, `create_request`, `change_request_status`,
`export_request_pdf`, `create_backup`, `restore_backup`,
`import_school_holidays`, `calendar_year`, `year_summary`, `record_error`,
`diagnostics_info`, `export_diagnostics`, `preview_migration`,
`import_migration` und `export_migration_report`.

Commands mit Datenzugriff geben Fehler als `Result` zurück. Datenbankzugriffe
laufen über den verwalteten `AppDatabase`-Zustand. Kann die Datenbank beim
Start nicht geöffnet werden, startet die Anwendung weiterhin; Daten-Commands
melden dann den Fehler. Der Frontend-Store wandelt fehlgeschlagene Aufrufe in
lesbare Ergebnisse um und meldet Backend-Fehler an das Diagnoseprotokoll.

## SQLite und Migrationen

Die Datenbank wird unter dem Tauri-App-Datenverzeichnis als
`urlaubstool.sqlite` geöffnet. `PRAGMA user_version` versioniert das Schema
(derzeit Version 2); Upgrades laufen pro Version in einer Transaktion. Neuere
unbekannte Schemata werden abgelehnt, statt zurückgestuft zu werden.

| Tabelle | Zweck |
|---|---|
| `settings` | Einzelne Einstellungen und Kalenderfarben |
| `vacation_requests` | Anträge und aktueller Status |
| `request_aza_dates` | AZA-Tage je Antrag |
| `request_status_events` | Statusverlauf |
| `export_records` | PDF-Exportnachweise |
| `calendar_sources` | Metadaten importierter Kalenderquellen |
| `school_breaks` | Importierte Schulferien mit exklusivem Enddatum |
| `migration_runs` | Idempotenz- und Ergebnisdaten des Legacy-Imports |
| `public_holidays` | Schema-Tabelle; die Laufzeit berechnet gesetzliche Feiertage derzeit aus dem Rust-Modul statt aus dieser Tabelle |

Fremdschlüssel sind eingeschaltet. Schreibvorgänge verwenden Transaktionen;
Dateien mit bestehenden Zielen werden bei Sicherungs- und PDF-Exporten nicht
überschrieben.

## Tests und Qualitätssicherung

Im Anwendungs-Repository:

```sh
npm run build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Die Node-Tests für die Oberfläche liegen im übergeordneten Arbeitsordner und
werden dort mit `npm test` ausgeführt. Ein ESLint-Script oder eine
ESLint-Konfiguration ist im Anwendungs-Repository derzeit nicht eingerichtet.

## Bekannte Architekturgrenzen

- `public_holidays` und der zugehörige `calendar_sources`-Quellentyp sind im
  aktuellen Laufzeitpfad ungenutzt. Feiertage werden offline in `holidays`
  berechnet. Die Tabelle bleibt vorerst bestehen, um keine Schemaänderung ohne
  Bedarf und Migrationsnutzen vorzunehmen.
- Die Oberfläche bietet eine Browser-Vorschau mit `localStorage`; diese ist
  keine alternative persistente Desktop-Datenbank.
- Die Tauri-Komposition kennt weiterhin `Database` direkt. Sie ist der
  Systemrand für lokale Datenbank- und Dateizugriffe und nicht Teil der Domain.
