# Urlaubstool – technische Dokumentation

Diese Dokumentation beschreibt die aktuell implementierte Architektur im
Repository. Sie ist eine Bestandsaufnahme und unterscheidet implementierte
Verantwortlichkeiten von nicht genutzten Schemaelementen. Das kompakte
Architekturdiagramm steht in [`docs/architecture.md`](docs/architecture.md).

## Architektur und Abhängigkeiten

```mermaid
flowchart TD
  subgraph Frontend["React / TypeScript"]
    App["src/App.tsx"]
    Store["src/store.ts"]
    Helpers["Kalender, Request-Historie,<br/>Halbtage, Datum, Summary"]
    Browser["Browser-Vorschau:<br/>localStorage"]
    App --> Store
    App --> Helpers
    App --> Browser
  end

  subgraph Tauri["Tauri / Systemgrenze"]
    Commands["src-tauri/src/main.rs<br/>Commands, Dialoge, AppDatabase"]
    Diagnostics["src-tauri/src/diagnostics.rs"]
    Commands --> Diagnostics
  end

  subgraph AppCrates["Anwendungs- und Fachschichten"]
    Api["crates/api<br/>DTOs, Use-Case-Abläufe"]
    Application["crates/application<br/>Berechnung, PDF-Aufbereitung,<br/>Repository-Ports"]
    Domain["crates/domain<br/>Fachregeln, Statusübergänge"]
    Holidays["crates/holidays<br/>Feiertage, ICS-Parser"]
    Migration["crates/migration<br/>Legacy-Vorschau und Import"]
  end

  subgraph Persistence["Persistenz"]
    Storage["crates/storage<br/>SQLite, Transaktionen,<br/>Backups, PDF-Dateiausgabe"]
    Sqlite[("SQLite")]
    PdfFiles[("Lokale PDF-Dateien")]
  end

  Store -. "Tauri invoke" .-> Commands
  App -. "Version, Berechnung, PDF invoke" .-> Commands
  Commands -->|"direkter Aufruf"| Api
  Commands -->|"direkter lokaler Dateizugriff"| Storage
  Api --> Application
  Api --> Holidays
  Api --> Migration
  Application --> Domain
  Application --> Holidays
  Holidays --> Domain
  Migration --> Application
  Storage -->|"implementiert Ports"| Application
  Storage --> Sqlite
  Storage --> PdfFiles
```

Die fachlichen Rust-Crates hängen nicht von Tauri oder SQLite ab. `api`
übersetzt Frontend-Daten in Anwendungsabläufe und verwendet für Persistenz nur
Ports aus `application`. `storage` implementiert diese Ports mit SQLite.
`src-tauri` ist der Composition Root und darf `Database` direkt kennen, um
Dateipfade, Datenbankzustand und Dialoge bereitzustellen. Die direkte
Storage-Abhängigkeit von `migration` besteht nur in dessen Tests.

### Modulverantwortlichkeiten

| Modul | Tatsächliche Verantwortung |
|---|---|
| `src/App.tsx` | React-Ansichten und UI-Abläufe |
| `src/store.ts` | Tauri-Aufrufe, DTO-Übertragung und Fehlerergebnisse |
| `src/half-units.ts`, `src/dates.ts`, `src/calendar.ts`, `src/aza.ts`, `src/history.ts`, `src/summary.ts` | UI-nahe Formatierung, Eingabe und Darstellung; keine maßgebliche Persistenz oder Backend-Fachvalidierung |
| `src-tauri/src/main.rs` | Tauri-Commands, Dateidialoge, Datenbankzustand, Systemzugriff und PDF-Export-Orchestrierung |
| `src-tauri/src/diagnostics.rs` | Lokales Diagnoseprotokoll |
| `crates/api` | DTOs, Eingabevalidierung, Use-Case-Koordination, geladener Persistenzkontext und Lifecycle-Aufrufe |
| `crates/application` | Berechnungsabläufe, Repository-Ports, Request-/Settings-Modelle und PDF-Aufbereitung |
| `crates/domain` | Fachregeln für Urlaubstage, Halbtagseinheiten und Statuswechsel |
| `crates/holidays` | Offline-Feiertagsregeln sowie Validierung und Parsing von KMK-ICS-Dateien |
| `crates/migration` | Erkennung, Vorschau, Validierung und atomarer Commit von Legacy-Dateien |
| `crates/storage` | SQLite-Schema und -Repository-Implementierungen, Transaktionen, Backups und PDF-Dateiausgabe |

## Application API und Persistence

`crates/api` greift nicht direkt auf SQLite zu und importiert weder
`Database` noch `StorageError`. Die Persistenzverträge liegen in
`crates/application`:

| Port | Zuständigkeit |
|---|---|
| `SettingsRepository` | Einstellungen laden und speichern |
| `RequestRepository` | Anträge, Statusereignisse und PDF-Exportnachweise |
| `CalendarRepository` | Schulferien laden und ersetzen |
| `BackupRepository` | Neue Sicherung erstellen und Datenbank wiederherstellen |
| `MigrationRepository` | Legacy-Import-Batch atomar anwenden |
| `ApplicationRepository` | Zusammengesetzter Port für die API |

`crates/storage::Database` implementiert diese Ports. Repositoryfehler werden
an der API-Grenze in einen API-Fehler übersetzt; die Storage-Fehlerart wird
nicht durch die Use Cases geleakt.

Zusammengehörige Änderungen verwenden SQLite-Transaktionen. Insbesondere
werden Antrag, AZA-Daten, initiales Statusereignis und ein optionaler
Exportnachweis beim Erstellen gemeinsam geschrieben. Scheitert der optionale
Exportnachweis, wird auch der Antrag zurückgerollt. Auch Statuswechsel,
Schulferien-Import, Legacy-Import und Schema-Upgrades werden transaktional
ausgeführt.

## Berechnung, Kalender und Halbtagseinheiten

1. Das Frontend sendet Zeitraum, Halbtagsauswahl und AZA-Tage.
2. `api` lädt Einstellungen und Schulferien über die Repository-Ports und
   ersetzt vom Client übermittelte fachliche Einstellungen durch den
   gespeicherten Stand.
3. `application` bildet die Berechnungsdaten und Kalenderfakten.
4. `domain` wendet die fachlichen Regeln an; Feiertage stammen aus `holidays`,
   Schulferien aus dem validierten Import.

Halbe Urlaubstage werden im Backend als ganzzahlige Halbtagseinheiten
gespeichert und berechnet. `src/half-units.ts` konvertiert für Eingabe,
Anzeige und Legacy-Werte; diese Frontend-Helfer sind keine maßgebliche
Berechnungsquelle. Damit wird Rundungsarithmetik mit Fließkommazahlen in den
Fachregeln vermieden.

`holidays` stellt die Feiertage beziehungsweise ICS-Fakten bereit. Die Domain
entscheidet nicht über Herkunft oder Parsing von Kalenderdateien, sondern
wertet fachlich bereitgestellte Tagesinformationen aus. Das ICS-Enddatum wird
als exklusiv behandelt.

## Request Lifecycle

### Erstellen und Exportieren

- Die API validiert Kennung, Zeitraum, AZA-Tage und gespeicherte Berechnungs-
  grundlagen und berechnet den Verbrauch serverseitig erneut.
- Der erwartete Verbrauch aus der Vorschau muss mit dem Backend-Ergebnis
  übereinstimmen, andernfalls wird nichts gespeichert.
- Antrag, AZA-Daten und Anfangsstatus `Draft` werden zusammen geschrieben.
  Wenn beim Erstellen bereits ein PDF-Exportnachweis übergeben wird, werden
  Draft, Statusereignis und Exportnachweis in derselben Transaktion geschrieben.
- Ein späterer PDF-Export eines gespeicherten Antrags berechnet dessen
  PDF-Daten anhand des gespeicherten Antrags erneut. Der PDF-Inhalt wird auf
  einem neuen lokalen Pfad gespeichert; SQLite hält Pfad, Zeit und optional
  SHA-256 als Nachweis fest.
- Beim erstmaligen Export wird `PdfRequestData` einmal erzeugt und an den
  Dateischreibpfad weitergereicht. Es gibt keine zweite Urlaubsberechnung im
  Dateiexport.

### Statusübergänge

Jeder persistente Statuswechsel läuft über `change_request_status` und wird in
der API durch `domain::validate_transition` geprüft. Die Storage-Implementierung
prüft den Übergang innerhalb der SQLite-Transaktion nochmals als
Integritätsbarriere. Eine Statusänderung direkt aus dem Frontend ohne Backend-
Use-Case ist nicht vorgesehen; `src/store.ts` ruft den Tauri-Command auf und
übernimmt erst dessen Ergebnis.

| Ausgangsstatus | Erlaubte Übergänge |
|---|---|
| Entwurf (`Draft`) | Exportiert, Gelöscht |
| Exportiert (`Exported`) | Genehmigt, Abgelehnt, Gelöscht |
| Genehmigt (`Approved`) | Abgelehnt |
| Abgelehnt (`Rejected`) | Archiviert, Gelöscht |
| Archiviert (`Archived`) | Gelöscht oder Wiederherstellung zum früheren Status |
| Gelöscht (`Deleted`) | Wiederherstellung ausschließlich zum früheren Status |

Eine Ablehnung erfordert einen nicht-leeren Grund. Nur eine erfolgreiche
PDF-Ausgabe erzeugt den Status `Exported`. Die Genehmigung wird zusätzlich
gegen den gespeicherten Jahresanspruch geprüft. Gelöscht ist ein
wiederherstellbarer Soft-Delete; es werden keine Antragszeilen physisch
entfernt. Für Wiederherstellung beziehungsweise Ent-Archivierung muss der
frühere Status aus den Statusereignissen bekannt sein. Die SQLite-Schreiblogik
lehnt unzulässige Übergänge auch dann ab, wenn sie nicht aus der API stammen.

## PDF-Fluss

1. Tauri orchestriert Dateidialoge und übergibt Anwendungsdaten.
2. Bei einem neuen Antrag bereitet `application::prepare_request_pdf` die
   `PdfRequestData` einmalig auf.
3. Bei einem bereits gespeicherten Antrag lädt die API den Antrag und
   Berechnungsgrundlagen und bereitet die PDF-Daten erneut auf.
4. `application` rendert anhand der eingebetteten Vorlage.
5. `storage` schreibt die Datei auf einen neuen Pfad und überschreibt keine
   vorhandene Datei.
6. API/Repository speichern Exportpfad, Zeit und optionalen Hash. Kann die
   Datenbank den Nachweis nach dem Schreiben nicht speichern, meldet der
   Tauri-Befehl ausdrücklich, dass das PDF bereits geschrieben, aber nicht am
   Antrag vermerkt wurde.

Damit bleiben PDF-Aufbereitung, Dialog-/Command-Orchestrierung und Dateispeicher
getrennt. Die fachliche Berechnung wird nicht in Tauri dupliziert.

## Legacy Migration

`crates/migration` liest unterstützte Legacy-Dateien zunächst lesend ein und
liefert eine Vorschau mit Hash, Datensatzanzahlen und Problemen. Beim Commit
werden Hash und Importbedingungen erneut geprüft. Quelldatei und Datenbank
werden vor der Übernahme gesichert. `MigrationRepository::apply_legacy_import`
schreibt den Batch transaktional und verhindert doppelte Übernahmen über die
Migrationskennung. Nach dem Import gleicht die API Anträge und Jahressummen mit
dem erwarteten Batch ab; bei Abweichungen wird die Sicherung zurückgespielt und
der Fehler gemeldet.

Die Verwendung des `UserSettings`-Anwendungsmodells beim Lesen einer alten
Settings-Datei ist eine Datenmodell-Abhängigkeit der Migration und keine
Abhängigkeit normaler Settings-Use-Cases von `migration`.

## SQLite-Datenmodell und Migrationen

`crates/storage/src/database.rs` verwaltet `PRAGMA user_version`; derzeit ist
Schema-Version 2 implementiert. Jede Version wird innerhalb einer Transaktion
angewandt. Eine unbekannte neuere Version wird abgelehnt und nicht
heruntergestuft. Fremdschlüssel sind eingeschaltet.

| Tabelle | Zweck |
|---|---|
| `settings` | Einzelner Einstellungsdatensatz einschließlich Kalenderfarben |
| `vacation_requests` | Anträge und aktueller Status |
| `request_aza_dates` | Zugeordnete AZA-Tage |
| `request_status_events` | Historie von Statuswechseln |
| `export_records` | PDF-Exportnachweise |
| `calendar_sources` | Metadaten von Kalenderquellen |
| `school_breaks` | Importierte Schulferien mit exklusivem Enddatum |
| `migration_runs` | Idempotenz- und Ergebnisdaten von Legacy-Imports |
| `public_holidays` | Schema-Tabelle; im aktuellen Laufzeitpfad ungenutzt, da Feiertage offline aus Rust-Regeln berechnet werden |

Es wurden für diese Architekturkorrekturen keine Schemaänderungen vorgenommen.

## Testabdeckung und Qualitätssicherung

Tests sind in den jeweiligen Rust-Crates als Unit-Tests abgelegt. Kritische
Bereiche enthalten Tests für Statusübergänge, Halbtagseinheiten,
Berechnungsregeln, PDF-Daten, SQLite-Upgrades und -Transaktionen,
Sicherungen/Wiederherstellung, Schulferien sowie idempotente und
abgleichgesicherte Legacy-Imports. Die neu ergänzten Regressionstests prüfen,
dass ein fehlgeschlagener initialer PDF-Export Antrag und Historie zurückrollt
und dass die API archivierte Anträge nur in den vorherigen Status
wiederherstellt. Ein instrumentierter Coverage-Prozentsatz wird nicht
generiert.

Im App-Repository:

```sh
npm run build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p urlaubstool-app
```

Node-Tests im übergeordneten Arbeitsrepository sind vom App-Repository
getrennt. Im App-Repository gibt es derzeit kein separates ESLint-Script.
