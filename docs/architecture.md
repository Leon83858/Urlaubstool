# Architektur und Datenflüsse

Diese Übersicht beschreibt den aktuellen Quellcode. Die Darstellung ist bewusst
eine Ist-Architektur und kein Versprechen, dass alle Crates bereits vollständig
unabhängig voneinander sind.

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
    Api["crates/api<br/>DTOs, Validierung und Ablaufsteuerung"]
    Application["crates/application<br/>Berechnung, Requests, Settings, PDF"]
    Domain["crates/domain<br/>Berechnungsregeln und Statusübergänge"]
    Holidays["crates/holidays<br/>Feiertage und KMK-ICS-Parser"]
    Migration["crates/migration<br/>Vorschau, Prüfung und Import alter Dateien"]
  end

  subgraph Persistence["Persistenz"]
    Storage["crates/storage<br/>SQLite, Migrationen, Sicherungen, PDF-Dateien"]
    SQLite[("Urlaubstool-Datenbank")]
  end

  Store -->|"Tauri invoke"| Commands
  App -->|"direkter invoke für Berechnung/PDF"| Commands
  Commands --> Api
  Api --> Application
  Api --> Holidays
  Api --> Migration
  Api --> Storage
  Application --> Domain
  Application --> Holidays
  Holidays --> Domain
  Migration -->|"Anwendungs-Ports und Modelle"| Application
  Storage -->|"implementiert Repository-Ports"| Application
  Storage --> SQLite
```

`crates/api` ist die Tauri-nahe Anwendungs-API: Sie baut DTOs, validiert
Eingaben, lädt gespeicherten Kontext und koordiniert Anwendungsfälle. Sie hängt
derzeit direkt von `crates/storage` ab und erhält daher nicht alle Persistenz
ausschließlich über Repository-Ports. `crates/storage` implementiert Ports und
Modelle aus `crates/application`. `crates/migration` verwendet zur Laufzeit
Anwendungsmodelle und -Ports; die konkrete Storage-Abhängigkeit dieses Crates
ist ausschließlich für Tests deklariert.

## Module und Zuständigkeiten

| Modul | Zuständigkeit |
|---|---|
| `src/App.tsx` | Ansichten, UI-Zustand und Zusammenspiel der Oberflächenfunktionen |
| `src/store.ts` | Tauri-Aufrufe, DTO-Abbildung, Fehlerergebnisse und Fehlerprotokoll-Aufrufe |
| `src/calendar.ts`, `history.ts`, `summary.ts`, `dates.ts`, `aza.ts`, `half-units.ts` | Deterministische Darstellung und UI-nahe Hilfslogik |
| `src/settings.ts`, `requests.ts`, `theme.ts` | Frontend-Modelle, Versionslesung und Theme |
| `src-tauri/src/main.rs` | Registrierung der Tauri-Commands, Dateidialoge, Datenbankzustand und Systemzugriffe |
| `src-tauri/src/diagnostics.rs` | Lokales, begrenztes und redigiertes Diagnoseprotokoll |
| `crates/api` | Frontend-DTOs, Validierung, gespeicherter Berechnungskontext und Use-Case-Koordination |
| `crates/application` | Urlaubsberechnung, Kalenderdaten, Request-/Settings-Ports, Status-/Migrationsmodelle und PDF-Erzeugung |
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

Statusänderungen werden gegen die Domain-Übergangstabelle geprüft. Ein
erfolgreicher PDF-Export speichert zusätzlich einen Exportnachweis. Gelöschte
Anträge bleiben als Status erhalten und können wiederhergestellt werden.

### Berechnung und Feiertage

Die API ersetzt vom Frontend übermittelte fachliche Einstellungen durch den
gespeicherten Stand. `crates/application` erstellt Kalenderfakten und delegiert
die Tagesbewertung an `crates/domain`. `crates/holidays` berechnet gesetzliche
Feiertage offline; es gibt dafür keine zweite Backend-/Frontend-Berechnung.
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
  `crates/application/assets`. Das PDF wird auf einem vom Nutzer gewählten Pfad
  neu angelegt; SQLite speichert Exportpfad und Zeit, nicht den PDF-Inhalt.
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

- Die API koordiniert Use-Cases, greift aber auch direkt auf den konkreten
  SQLite-`Database`-Typ zu. Eine spätere stärkere Inversion könnte
  Repository-Ports in der API durchgängig nutzen; dafür wäre ein breiterer
  Architekturumbau erforderlich.
- `public_holidays` und der zugehörige `calendar_sources`-Quellentyp sind im
  aktuellen Laufzeitpfad ungenutzt. Feiertage werden offline in `holidays`
  berechnet. Die Tabelle bleibt vorerst bestehen, um keine Schemaänderung ohne
  Bedarf und Migrationsnutzen vorzunehmen.
- Die Oberfläche bietet eine Browser-Vorschau mit `localStorage`; diese ist
  keine alternative persistente Desktop-Datenbank.
