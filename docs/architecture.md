# Architektur und Datenflüsse

Diese Übersicht bildet den aktuellen Quellcode ab. Die vollständige
Modul-, Datenfluss-, Datenbank- und Testdokumentation steht in
[`../dokumentation.md`](../dokumentation.md).

## Überblick

```mermaid
flowchart LR
  subgraph User["1. Employee / User"]
    Employee(("Mitarbeiter/in"))
  end

  subgraph Frontend["2. React Frontend"]
    App["React UI<br/>src/App.tsx"]
    Store["Tauri-Aufrufe<br/>src/store.ts"]
    History["History-Filter und Sortierung<br/>src/history.ts"]
    Records["Request Records<br/>src/requests.ts"]
    Browser["Browser-Vorschau<br/>localStorage"]
    App --> Store
    App --> History
    App --> Browser
    History --> Records
  end

  subgraph Host["3. Tauri Desktop Host"]
    Commands["Commands + Composition Root<br/>src-tauri/src/main.rs"]
    Diagnostics["Diagnostics<br/>src-tauri/src/diagnostics.rs"]
    Commands --> Diagnostics
  end

  subgraph ApiCrate["4. API Crate"]
    Api["DTOs und Use-Case-Orchestrierung<br/>crates/api"]
  end

  subgraph ApplicationCrate["5. Application Crate"]
    Calculation["Urlaubsberechnung<br/>application::calculate_vacation"]
    PdfGenerator["PDF-Aufbereitung und Renderer<br/>application::pdf"]
    AppModels["Request-, Settings- und<br/>Kalendermodelle / -regeln"]
    Ports["Repository Ports<br/>Request, Settings, Calendar, Backup,<br/>Migration und PDF-Datei"]
    ParserPort["SchoolHolidayCalendarParser"]
    PdfGenerator -->|"verwendet Calculation-Modelle<br/>und Standalone-Helper"| Calculation
  end

  subgraph DomainCrate["6. Domain Crate"]
    Domain["Fachliche Modelle, Halbtagseinheiten,<br/>Urlaubs- und Statusregeln"]
  end

  subgraph HolidaysCrate["7. Holidays Crate"]
    Holidays["Offline-Feiertagsregeln<br/>und Bundesland-Codes"]
  end

  subgraph MigrationCrate["8. Migration Crate"]
    Migration["Legacy-Parsing, Vorschau,<br/>Quellensicherung und Import-Commit"]
  end

  subgraph StorageCrate["9. Storage Crate"]
    Adapter["SqliteRepositoryAdapter"]
    Database["Database<br/>SQLite-Verbindung, Schema, Transaktionen"]
    PdfStorage["PdfFileStorage"]
    IcsParser["SchoolHolidayIcsParser"]
  end

  subgraph Persistence["10. SQLite und Dateisystem"]
    Sqlite[("SQLite-Datei<br/>u. a. request_status_events,<br/>export_records")]
    PdfFiles[("PDF-Dateien")]
    SourceFiles[("Ausgewählte ICS- und<br/>Legacy-Dateien")]
    Backups[("Datenbank- und<br/>Quellensicherungen")]
  end

  Employee -. "Bedienung" .-> App
  Store -. "Tauri invoke" .-> Commands
  Commands -->|"Compile-Time-Abhängigkeit"| Api
  Commands -->|"Composition Root erzeugt"| Adapter
  Commands -->|"stellt Adapter bereit"| PdfStorage
  Commands -->|"stellt Parser bereit"| IcsParser
  Commands -. "ruft Use Cases auf" .-> Api
  Commands -. "liest ausgewählte ICS-Datei" .-> SourceFiles
  Commands -. "ermittelt Datenbankpfad für Sicherungen" .-> Adapter

  Api -->|"Compile-Time-Abhängigkeit"| Calculation
  Api -->|"Compile-Time-Abhängigkeit"| PdfGenerator
  Api -->|"Compile-Time-Abhängigkeit"| AppModels
  Api -->|"Compile-Time-Abhängigkeit"| Ports
  Api -->|"Compile-Time-Abhängigkeit"| Migration
  Api -. "berechnet einmal" .-> Calculation
  Api -. "übergibt vorhandenes Ergebnis" .-> PdfGenerator
  Api -. "Repository-Aufrufe" .-> Adapter
  Api -. "Parser-Aufruf" .-> IcsParser
  Api -. "PDF-Datei speichern / Rollback" .-> PdfStorage
  Api -. "Datenbank-Backup" .-> Adapter

  Calculation -->|"Compile-Time-Abhängigkeit"| Domain
  Calculation -->|"Compile-Time-Abhängigkeit"| Holidays
  Calculation -. "wendet Fachregeln an" .-> Domain
  Calculation -. "verwendet Feiertagsregeln" .-> Holidays
  Migration -->|"Compile-Time-Abhängigkeit"| Ports
  Migration -. "Import über Repository-Port" .-> Adapter
  Migration -. "liest / sichert Legacy-Datei" .-> SourceFiles
  Migration -. "schreibt Quellensicherung" .-> Backups

  Adapter -->|"implementiert Ports"| Ports
  Adapter -->|"Compile-Time-Abhängigkeit"| Database
  PdfStorage -->|"implementiert PdfFileRepository"| Ports
  IcsParser -->|"implementiert Parser-Port"| ParserPort
  IcsParser -->|"Compile-Time-Abhängigkeit"| Holidays
  IcsParser -. "validiert Bundeslandcode" .-> Holidays
  Database -. "SQL und Transaktionen" .-> Sqlite
  PdfStorage -. "schreibt / entfernt PDF-Dateien" .-> PdfFiles
  Database -. "legt Datenbank-Backups an" .-> Backups
```

Durchgezogene Pfeile zwischen Rust-Komponenten markieren Compile-Time-
Abhängigkeiten; gestrichelte Pfeile markieren Laufzeitaufrufe und
Dateisystem-/Datenbankzugriffe. Der Cargo-Workspace-Abhängigkeitsgraph ist
gerichtet: `src-tauri` → `api` und `storage`; `api` → `application` und
`migration`; `application` → `domain` und `holidays`; `migration` → `application`;
`storage` → `application` und `holidays`; `holidays` → `domain`. Die
`src-tauri`-Abhängigkeit auf `application` ist ausschließlich eine
Testabhängigkeit. Es gibt keine direkte produktive Tauri→Application-Kante.

`crates/api` enthält die transportnahen DTOs und orchestriert die Use Cases.
Die Berechnung erhält ihren gespeicherten Kontext über Application-Ports; Werte
wie Arbeitstage, Anspruch und Kontostand aus dem UI-Transport werden nicht als
maßgebliche Fachwerte übernommen. `crates/application` enthält Repository-Ports, Anwendungsmodelle,
Berechnungs-/Kalenderfunktionen und PDF-Komponenten. `crates/domain`
enthält fachliche Regeln und hängt weder von SQLite noch Tauri ab.

`RequestRepository` umfasst Anträge, Statusereignisse und PDF-Exportnachweise;
ein separates History-Repository existiert nicht. `SqliteRepositoryAdapter`
implementiert die SQLite-Ports und delegiert SQL an `Database`, das Verbindung,
Schema und Transaktionen kapselt. Tauri öffnet und hält den Adapter; reguläre
CRUD-Operationen laufen über API und Ports. Für Sicherungen liest Tauri den
Datenbankpfad zur Bestimmung des Zielordners, während Dateioperationen über
`BackupRepository` bzw. `Database` ausgeführt werden.

Der `SchoolHolidayCalendarParser` ist ein Application-Port. Die konkrete
KMK-ICS-Implementierung liegt in `crates/storage`; Tauri liest die ausgewählte
ICS-Datei und übergibt den Inhalt an die API. Der Parser validiert und
normalisiert Ferienzeiträume, die API persistiert sie über
`CalendarRepository`. `crates/holidays` enthält Offline-Feiertagsregeln und
Bundesland-Codes; die fachliche Urlaubsberechnung bleibt in Application und
Domain.

Die Legacy-Vorschau und der Import laufen über API und `crates/migration`.
Die API sichert die Datenbank über `BackupRepository`; die Migration sichert
die Quelldatei und schreibt Importdaten über `MigrationRepository`. Die
Erstellung des Sicherungsordners erfolgt im Storage-Backupadapter bzw. im
Migration-Dateiadapter, nicht durch direkte Dateisystemzugriffe der API.

Beim neuen PDF-Antrag berechnet die API den Antrag einmal, erzeugt aus diesem
Ergebnis die PDF-Daten und koordiniert PDF-Datei und Exportnachweis. Ein
fehlgeschlagener Datenbank-Commit entfernt die neu geschriebene PDF-Datei;
Request und Exportnachweis werden gemeinsam in einer SQLite-Transaktion
geschrieben. PDF-Dateien liegen im Dateisystem; `export_records` enthält
Metadaten und den Pfad, nicht die PDF-Bytes.
