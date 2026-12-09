# Architektur und Datenflüsse

Die Diagramme bilden die tatsächlichen TypeScript-Imports und den Cargo-
Workspace ab. Durchgezogene Linien markieren Compile-Time-Abhängigkeiten;
gestrichelte Linien markieren Laufzeitaufrufe und Port-Implementierungen.

## React-Frontend

```mermaid
flowchart LR
  subgraph Frontend["React Frontend · src/"]
    Entry["main.tsx"]
    App["App.tsx"]
    Store["store.ts<br/>Command-Aufruf-Adapter"]
    Requests["requests.ts"]
    Settings["settings.ts"]
    Calendar["calendar.ts"]
    History["history.ts"]
    Summary["summary.ts"]
    Theme["theme.ts"]
    HalfUnits["half-units.ts"]
    PdfFlow["pdf-flow.ts<br/>keine Runtime-Importstelle"]
    Helpers["dates.ts<br/>aza.ts<br/>day-details.ts"]
    BrowserStorage[("localStorage<br/>Browser-Vorschau")]
  end

  TauriApi["@tauri-apps/api/core<br/>invoke, isTauri"]
  RustCommands["Tauri Commands<br/>src-tauri/src/main.rs"]

  Entry --> App
  Entry --> Theme
  App --> Store
  App --> Requests
  App --> Settings
  App --> Calendar
  App --> History
  App --> Summary
  App --> Theme
  App --> HalfUnits
  App --> Helpers
  Store --> Requests
  Store --> Settings
  Store --> Calendar
  Store --> Summary
  Requests --> HalfUnits
  Settings --> HalfUnits
  Calendar --> Requests
  History --> Requests
  Summary --> Requests
  App -->|"importiert invoke / isTauri"| TauriApi
  App -. "injiziert invoke in den Store" .-> Store
  Store -. "führt den injizierten Callback aus" .-> TauriApi
  TauriApi -. "IPC invoke" .-> RustCommands
  App -. "Browser-Vorschau" .-> BrowserStorage
```

`pdf-flow.ts` ist eine vorhandene, eigenständige Hilfsdatei, wird aber von
keinem Runtime-Modul in `src/` importiert. Deshalb ist sie dargestellt, aber
mit keiner aktiven Runtime-Kante verbunden. `App.tsx` importiert außerdem die
kleinen Helfer `dates.ts`, `aza.ts` und `day-details.ts`, die zur besseren
Lesbarkeit gemeinsam gruppiert sind.

## Rust-Crates, Adapter und Persistenz

```mermaid
flowchart LR
  subgraph TauriHost["Tauri Desktop Host · src-tauri/"]
    Commands["main.rs<br/>Command-Handler und Registrierung"]
    Composition["main.rs<br/>AppDatabase, open_database,<br/>Adapter-Lebenszyklus"]
    Diagnostics["diagnostics.rs"]
    Composition -->|"registriert Commands"| Commands
    Commands --> Diagnostics
  end

  subgraph ApiCrate["API Crate · crates/api"]
    Api["lib.rs<br/>DTOs, Eingabevalidierung,<br/>Use-Case-Orchestrierung"]
  end

  subgraph ApplicationCrate["Application Crate · crates/application"]
    AppCalculation["calculation.rs<br/>Berechnung und Kalenderjahr"]
    AppCalendar["calendar.rs<br/>Kalendermodelle und Parser-Port"]
    AppRequests["requests.rs<br/>RequestRepository und Regeln"]
    AppSettings["settings.rs<br/>SettingsRepository und Modell"]
    AppMigration["migration.rs<br/>MigrationRepository und Modelle"]
    AppPdf["pdf.rs<br/>PDF-Aufbereitung und Renderer"]
    AppPorts["repository.rs<br/>CalendarRepository,<br/>BackupRepository, PdfFileRepository,<br/>ApplicationRepository"]
    ParserPort["SchoolHolidayCalendarParser<br/>in calendar.rs"]
    AppPdf -->|"verwendet Calculation-Typen;<br/>Standalone-Helper berechnet selbst"| AppCalculation
  end

  subgraph DomainCrate["Domain Crate · crates/domain"]
    DomainRules["Fachliche Modelle und Regeln<br/>Urlaubsberechnung, Halbtagseinheiten,<br/>Statusübergänge und Validierung"]
  end

  subgraph HolidaysCrate["Holidays Crate · crates/holidays"]
    HolidayRules["german_public.rs<br/>Feiertage und GermanState-Codes"]
  end

  subgraph MigrationCrate["Migration Crate · crates/migration"]
    MigrationPreview["preview.rs<br/>Legacy-Erkennung, Parsing,<br/>Vorschau und Validierung"]
    MigrationCommit["commit.rs<br/>Import-Commit"]
    SourceBackup["backup.rs<br/>Quellensicherung"]
    MigrationPreview --> MigrationCommit
    MigrationCommit --> SourceBackup
  end

  subgraph StorageCrate["Storage Crate · crates/storage"]
    SqliteAdapter["SqliteRepositoryAdapter"]
    Database["Database<br/>SQLite-Verbindung, Schema,<br/>Transaktionen und Backup"]
    PdfFileStorage["PdfFileStorage"]
    IcsParser["SchoolHolidayIcsParser"]
    SqliteAdapter --> Database
  end

  subgraph Persistence["Persistence · SQLite und Dateisystem"]
    SqliteFile[("SQLite-Datei<br/>Requests, Statusereignisse,<br/>Settings, Kalender, export_records")]
    PdfFiles[("PDF-Dateien")]
    ImportFiles[("Ausgewählte ICS- und<br/>Legacy-Dateien")]
    BackupFiles[("Datenbank- und<br/>Quellensicherungen")]
  end

  Commands -->|"Cargo: src-tauri → api"| Api
  Composition -->|"Cargo: src-tauri → storage"| SqliteAdapter
  Commands -. "ruft API-Use-Cases auf" .-> Api
  Composition -. "öffnet und hält Adapter" .-> SqliteAdapter
  Commands -. "stellt PDF-Adapter beim Use Case bereit" .-> PdfFileStorage
  Commands -. "stellt ICS-Parser beim Use Case bereit" .-> IcsParser
  Commands -. "liest ausgewählte ICS-Datei" .-> ImportFiles

  Api -->|"Cargo: api → application"| AppPorts
  Api -->|"Cargo: api → migration"| MigrationPreview
  Api -. "berechnet einmal mit gespeichertem Kontext" .-> AppCalculation
  Api -. "übergibt vorhandenes Ergebnis" .-> AppPdf
  Api -. "ruft Repository-Ports auf" .-> SqliteAdapter
  Api -. "ruft Parser-Port auf" .-> IcsParser
  Api -. "speichert PDF / kompensiert Fehler" .-> PdfFileStorage
  Api -. "koordiniert Migration und Backup" .-> MigrationPreview

  AppCalculation -->|"Cargo: application → domain"| DomainRules
  AppRequests -->|"Cargo: application → domain"| DomainRules
  AppCalculation -->|"Cargo: application → holidays"| HolidayRules
  HolidayRules -->|"Cargo: holidays → domain"| DomainRules
  MigrationCommit -->|"Cargo: migration → application"| AppMigration
  SqliteAdapter -->|"Cargo: storage → application"| AppPorts
  IcsParser -->|"Cargo: storage → application"| ParserPort
  IcsParser -->|"Cargo: storage → holidays"| HolidayRules

  SqliteAdapter -. "implementiert RequestRepository" .-> AppRequests
  SqliteAdapter -. "implementiert SettingsRepository" .-> AppSettings
  SqliteAdapter -. "implementiert CalendarRepository und BackupRepository" .-> AppPorts
  SqliteAdapter -. "implementiert MigrationRepository" .-> AppMigration
  PdfFileStorage -. "implementiert PdfFileRepository" .-> AppPorts
  IcsParser -. "implementiert SchoolHolidayCalendarParser" .-> ParserPort
  MigrationCommit -. "Import über MigrationRepository" .-> SqliteAdapter
  MigrationPreview -. "liest Legacy-Datei" .-> ImportFiles
  SourceBackup -. "kopiert Quelldatei" .-> BackupFiles

  Database -. "SQL, Transaktionen und export_records" .-> SqliteFile
  Database -. "schreibt Datenbank-Backup" .-> BackupFiles
  PdfFileStorage -. "schreibt oder entfernt PDF" .-> PdfFiles
```

Die produktiven Cargo-Abhängigkeiten zwischen Workspace-Crates sind:
`src-tauri → api, storage`; `api → application, migration`;
`application → domain, holidays`; `migration → application`;
`storage → application, holidays`; `holidays → domain`.
`src-tauri → application` ist ausschließlich eine Testabhängigkeit und daher
nicht als produktive Kante dargestellt. Die einzelnen `Cargo.toml`-Dateien
enthalten zusätzlich externe Libraries; die Grafik hebt die Abhängigkeiten
zwischen den Workspace-Crates hervor.

Dev-Dependencies sind separat zu betrachten: `src-tauri → application`,
`api → storage`, `migration → storage`; außerdem verwenden `api` und `domain`
`serde_json` sowie `application` `pdf-extract` ausschließlich in Tests. Die
Runtime-Abhängigkeit des Frontends auf `@tauri-apps/api/core` ist ein
JavaScript-Paketimport und keine Cargo-Abhängigkeit.

Die Repository-Ports liegen bei ihren fachlichen Anwendungsmodellen:
`RequestRepository` in `requests.rs`, `SettingsRepository` in `settings.rs`,
`MigrationRepository` in `migration.rs`, der ICS-Parser-Port in `calendar.rs`
und `CalendarRepository`, `BackupRepository` sowie `PdfFileRepository` in
`repository.rs`. `SqliteRepositoryAdapter` implementiert Datenbank-Ports und
delegiert SQL an `Database`; `Database` implementiert selbst keine
Repository-Ports. Domain und Holidays haben keine SQLite- oder
Tauri-Abhängigkeit.

PDF-Dateien liegen im Dateisystem. `export_records` enthält PDF-Metadaten und
den Dateipfad, nicht die PDF-Bytes. Bei einem neuen PDF-Antrag berechnet die
API einmal und übergibt das Ergebnis zur PDF-Aufbereitung. ICS-Dateien werden
vom Tauri-Host gelesen und über den Application-Parser-Port validiert; die
Legacy-Dateiverarbeitung ist in `crates/migration` getrennt von den
Application-Migrationsmodellen und -Ports.
