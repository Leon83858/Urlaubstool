# Architektur und Datenflüsse

Diese Übersicht bildet den aktuellen Quellcode ab. Die vollständige
Modul-, Datenfluss-, Datenbank- und Testdokumentation steht in
[`../dokumentation.md`](../dokumentation.md).

## Überblick

```mermaid
flowchart LR
  subgraph UI["React / TypeScript"]
    App["src/App.tsx"]
    Store["Tauri-Aufrufe<br/>src/store.ts"]
    History["History-Filter und Sortierung<br/>src/history.ts"]
    Records["Request Records<br/>src/requests.ts"]
    BrowserStorage["Browser-Vorschau<br/>localStorage"]
    App --> Store
    App --> History
    App --> BrowserStorage
    History --> Records
  end

  subgraph Tauri["Tauri-Systemgrenze"]
    Commands["Commands und Composition Root<br/>src-tauri/src/main.rs"]
    Diagnostics["Diagnoseprotokoll<br/>src-tauri/src/diagnostics.rs"]
    Commands --> Diagnostics
  end

  subgraph UseCases["Use Cases und Fachlogik"]
    Api["Use-Case API<br/>crates/api"]
    Application["Application Services<br/>crates/application"]
    Calculation["Vacation Calculation"]
    PdfGenerator["PDF-Aufbereitung und Renderer"]
    Ports["Repository Ports<br/>RequestRepository inkl. Verlauf,<br/>Settings, Calendar, Backup, Migration,<br/>PDF-Datei"]
    CalendarParserPort["SchoolHolidayCalendarParser<br/>Application Port"]
    Migration["Legacy-Parser und Commit<br/>crates/migration"]
    Holidays["Offline-Feiertagsregeln<br/>crates/holidays"]
    Domain["Domain-Regeln und Statusübergänge<br/>crates/domain"]
    Application --> Calculation
    Application --> PdfGenerator
    Application --> Domain
    Application --> Holidays
    PdfGenerator --> Calculation
    Holidays --> Domain
  end

  subgraph Infrastructure["Infrastructure / Storage"]
    SqliteRepository["SQLite Repository Adapter<br/>crates/storage::SqliteRepositoryAdapter"]
    SqliteDatabase["SQLite Database / Connection<br/>crates/storage::Database"]
    SqliteFile[("SQLite-Datei")]
    ExportRecords["export_records<br/>PDF-Pfad, Zeit, optionaler Hash"]
    PdfFileStorage["PDF-Dateiadapter<br/>crates/storage::PdfFileStorage"]
    PdfFiles[("Lokale PDF-Dateien")]
    SchoolIcsParser["KMK-ICS Parser<br/>crates/storage::SchoolHolidayIcsParser"]
    SqliteRepository --> SqliteDatabase
    SqliteDatabase --> SqliteFile
    SqliteDatabase --> ExportRecords
    PdfFileStorage --> PdfFiles
    SchoolIcsParser --> Holidays
  end

  Store -. "Tauri invoke" .-> Commands
  Commands -->|"Commands rufen Use Cases auf"| Api
  Commands -->|"Composition Root erzeugt Adapter"| SqliteRepository
  Commands -. "liest Adapterpfad für Backup-/Migrationssicherung" .-> SqliteRepository
  Commands -->|"stellt PDF-Adapter bereit"| PdfFileStorage
  Commands -->|"Composition Root stellt Parser bereit"| SchoolIcsParser
  Api -->|"Use-Case-Koordination"| Application
  Api -->|"Antrags-, Settings- und Kalenderzugriffe"| Ports
  Api -->|"ICS-Import über Parser-Port"| CalendarParserPort
  Api -->|"Vorschau und Import"| Migration
  Migration -->|"Import über Port"| Ports
  SqliteRepository -->|"implementiert"| Ports
  PdfFileStorage -->|"implementiert"| Ports
  SchoolIcsParser -->|"implementiert"| CalendarParserPort
  Api -. "Port-Aufrufe am bereitgestellten Adapter" .-> SqliteRepository
  Api -. "PDF-Datei speichern / Rollback" .-> PdfFileStorage
  App -->|"zeigt Daten aus"| History
```

Durchgezogene Pfeile zwischen Rust-Komponenten zeigen direkte
Compile-Time-Abhängigkeiten; gestrichelte Pfeile zeigen UI- oder
Port-Aufrufe zur Laufzeit. `crates/api` ist die Use-Case-Fassade und greift
über Application-Ports auf Persistenz zu. `crates/application` stellt die
Repository-Ports und fachlichen Services bereit; die API koordiniert diese
Services mit den Ports. `RequestRepository` umfasst Anträge,
Statusereignisse und Exportnachweise; es gibt kein separates
History-Repository. `SqliteRepositoryAdapter` in `crates/storage` implementiert
die SQLite-Repository-Ports und führt die SQL-Zugriffe über `Database` aus,
das die Verbindung, das Schema und Transaktionen kapselt. Tauri öffnet und hält
den Adapter und übergibt ihn an die API. Nur für die Ablage von Backup- und
Migrationssicherungen liest Tauri den Adapter-Datenbankpfad; CRUD und SQL
laufen nicht in Commands. Domain und Application hängen nicht von SQLite oder
Tauri ab.

Der `SchoolHolidayCalendarParser` ist ein Application-Port. Die konkrete
KMK-ICS-Implementierung liegt in `crates/storage` neben den anderen
Infrastrukturadaptern. Sie liefert validierte Ferienzeiträume; die API
persistiert diese über `CalendarRepository`. `crates/holidays` enthält nur
Offline-Feiertagsregeln. Die Application-Schicht stellt Kalenderfakten bereit,
während die Domain ausschließlich diese Fakten auf die fachlichen Urlaubsregeln
anwendet.

Beim neuen PDF-Antrag berechnet die API den Antrag einmal, erzeugt aus diesem
Ergebnis die PDF-Daten und koordiniert PDF-Datei und Exportnachweis. Ein
fehlgeschlagener Datenbank-Commit entfernt die neu geschriebene PDF-Datei;
die Request- und Exportdaten werden gemeinsam in einer SQLite-Transaktion
geschrieben. Bei einem bestehenden Antrag folgen PDF-Datei und Exportnachweis
demselben Use-Case-/Port-Pfad.
