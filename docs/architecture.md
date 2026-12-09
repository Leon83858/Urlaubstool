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
    Ports["Repository Ports<br/>Request, Settings, Calendar,<br/>Backup, Migration, PDF-Datei"]
    Migration["Legacy-Parser und Commit<br/>crates/migration"]
    Holidays["Feiertage und ICS<br/>crates/holidays"]
    Domain["Domain-Regeln und Statusübergänge<br/>crates/domain"]
    Application --> Calculation
    Application --> PdfGenerator
    Application --> Domain
    Application --> Holidays
    PdfGenerator --> Calculation
    Holidays --> Domain
  end

  subgraph Infrastructure["Infrastructure / Storage"]
    SqliteRepository["SQLite Repository<br/>crates/storage::Database"]
    SqliteFile[("SQLite-Datei")]
    ExportRecords["export_records<br/>PDF-Pfad, Zeit, optionaler Hash"]
    PdfFileStorage["PDF-Dateiadapter<br/>crates/storage::PdfFileStorage"]
    PdfFiles[("Lokale PDF-Dateien")]
    SqliteRepository --> SqliteFile
    SqliteRepository --> ExportRecords
    ExportRecords --> SqliteFile
    PdfFileStorage --> PdfFiles
  end

  Store -. "Tauri invoke" .-> Commands
  Commands -->|"Commands rufen Use Cases auf"| Api
  Commands -->|"Composition Root erzeugt Adapter"| SqliteRepository
  Commands -->|"stellt PDF-Adapter bereit"| PdfFileStorage
  Api -->|"Use-Case-Koordination"| Application
  Api -->|"Antrags-, Settings- und Kalenderzugriffe"| Ports
  Api -->|"Vorschau und Import"| Migration
  Migration -->|"Import über Port"| Ports
  SqliteRepository -->|"implementiert"| Ports
  PdfFileStorage -->|"implementiert"| Ports
  Api -. "Port-Aufrufe am bereitgestellten Adapter" .-> SqliteRepository
  Api -. "PDF-Datei speichern / Rollback" .-> PdfFileStorage
  App -->|"zeigt Daten aus"| History
```

Durchgezogene Pfeile zwischen Rust-Komponenten zeigen direkte
Compile-Time-Abhängigkeiten; gestrichelte Pfeile zeigen UI- oder
Port-Aufrufe zur Laufzeit. `crates/api` ist die Use-Case-Fassade und greift
über Application-Ports auf Persistenz zu. `crates/application` stellt die
Ports und fachlichen Services bereit; die API koordiniert diese Services mit
den Ports. Die konkrete SQLite-Implementierung liegt in `crates/storage`.
`src-tauri` kennt `Database` nur am Composition Root, um den Adapter zu öffnen
und bereitzustellen; Commands führen kein SQL aus. Domain und Application
hängen nicht von SQLite oder Tauri ab.

Beim neuen PDF-Antrag berechnet die API den Antrag einmal, erzeugt aus diesem
Ergebnis die PDF-Daten und koordiniert PDF-Datei und Exportnachweis. Ein
fehlgeschlagener Datenbank-Commit entfernt die neu geschriebene PDF-Datei;
die Request- und Exportdaten werden gemeinsam in einer SQLite-Transaktion
geschrieben. Bei einem bestehenden Antrag folgen PDF-Datei und Exportnachweis
demselben Use-Case-/Port-Pfad.
