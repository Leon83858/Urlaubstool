# Urlaubstool – technische Dokumentation

Diese Dokumentation beschreibt die aktuell implementierte Architektur im
Repository. Sie ist eine Bestandsaufnahme und unterscheidet implementierte
Verantwortlichkeiten von nicht genutzten Schemaelementen. Das kompakte
Architekturdiagramm steht in [`docs/architecture.md`](docs/architecture.md).

## Projektübersicht und Technologie

Urlaubstool ist eine lokal ausgeführte Desktopanwendung zur Urlaubsberechnung
und Verwaltung von Urlaubsanträgen. Die React-Oberfläche kommuniziert über
Tauri mit Rust; fachliche Regeln und gespeicherte Desktopdaten liegen im
Backend. Persistenz erfolgt mit SQLite, PDF-Formulare werden aus einer
eingebetteten Vorlage erzeugt. Feiertage werden offline berechnet,
Schulferien kommen aus lokal importierten KMK-ICS-Dateien.

| Bereich | Technologie |
|---|---|
| Desktop-Shell und IPC | Tauri 2 |
| UI | React 19, TypeScript, Vite |
| Backend | Rust 2021, Workspace mit Domain-, Application-, API-, Holiday-, Migration- und Storage-Crates |
| Persistenz | SQLite über `rusqlite`, versioniertes Schema |
| Dokumente | PDF-Vorlage mit `lopdf`, lokaler Dateiexport |
| Kalenderdaten | Rust-Feiertagsregeln, KMK-ICS-Parser in der Infrastructure |

## Architektur und Abhängigkeiten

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
maßgebliche Fachwerte übernommen. `crates/application` enthält Repository-
Ports, Anwendungsmodelle und Berechnungs-/PDF-Komponenten. `crates/domain`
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

PDF-Dateien liegen im Dateisystem; `export_records` enthält Metadaten und den
Pfad, nicht die PDF-Bytes. Beim neuen PDF-Antrag berechnet die API den Antrag
einmal, erzeugt aus diesem Ergebnis die PDF-Daten und koordiniert PDF-Datei und
Exportnachweis. Ein fehlgeschlagener Datenbank-Commit entfernt die neu
geschriebene PDF-Datei; Request und Exportnachweis werden gemeinsam in einer
SQLite-Transaktion geschrieben.

### Modulverantwortlichkeiten

| Modul | Tatsächliche Verantwortung |
|---|---|
| `src/App.tsx` | React-Ansichten und UI-Abläufe |
| `src/store.ts` | Tauri-Aufrufe, DTO-Übertragung und Fehlerergebnisse |
| `src/half-units.ts`, `src/dates.ts`, `src/calendar.ts`, `src/aza.ts`, `src/history.ts`, `src/summary.ts` | UI-nahe Formatierung, Eingabe und Darstellung; keine maßgebliche Persistenz oder Backend-Fachvalidierung |
| `src-tauri/src/main.rs` | Tauri-Commands, Composition Root, Dateidialoge, ICS-Dateizugriff und Datenbankzustand; keine direkte produktive Application-Abhängigkeit |
| `src-tauri/src/diagnostics.rs` | Lokales Diagnoseprotokoll |
| `crates/api` | DTOs, Eingabevalidierung, Use-Case-Koordination, geladener Persistenzkontext und Lifecycle-Aufrufe; keine direkte SQLite- oder Dateisystempersistenz |
| `crates/application` | Repository-Ports, Request-/Settings-/Kalendermodelle, Berechnung, Request-Regeln und PDF-Aufbereitung/Renderer |
| `crates/domain` | Fachregeln für Urlaubstage, Halbtagseinheiten und Statuswechsel |
| `crates/holidays` | Offline-Feiertagsregeln und Bundesland-Codes |
| `crates/migration` | Erkennung, Vorschau, Validierung, Quelldateisicherung und atomarer Commit von Legacy-Dateien |
| `crates/storage` | SQLite-Schema und -Repository-Implementierungen, Transaktionen, Backups, KMK-ICS-Parser sowie PDF-Dateiadapter |

### API- und Dependency-Audit

`crates/api/src/lib.rs` bündelt mehrere verwandte Endpunkte hinter einer
öffentlichen Use-Case-Fassade. Eine Aufteilung in Request-, Settings-,
Calendar-, PDF- und Migration-Module wurde nicht allein wegen der Dateigröße
vorgenommen: DTOs, Fehlerabbildung und Repository-Helfer werden gemeinsam
verwendet, und die vorhandene Gruppierung ist testbar. Eine spätere Aufteilung
wäre nur dann sinnvoll, wenn diese Verantwortlichkeiten eigenständige interne
Grenzen erhalten; aktuell ist keine notwendige Extraktion nachgewiesen.

Der normale Cargo-Abhängigkeitsgraph ist azyklisch. `src-tauri` hängt produktiv
von `api` und `storage` ab; `urlaubstool-application` ist dort ausschließlich
eine Testabhängigkeit. `serde_json` bleibt eine Runtime-Abhängigkeit, weil das
Diagnoseprotokoll es produktiv verwendet. `cargo tree -d` zeigt nur
transitive Versionsduplikate (`thiserror` 1.x über `ical` gegenüber 2.x im
Workspace sowie unterschiedliche `syn`-Versionen der Proc-Macros); es gibt
keine nachgewiesene direkte Workspace-Duplikation, die eine Änderung
rechtfertigt.

## Application API und Persistence

`crates/api` greift nicht direkt auf SQLite oder das Dateisystem zu und
importiert weder `Database` noch `StorageError`. Die Persistenzverträge liegen in
`crates/application`:

| Port | Zuständigkeit |
|---|---|
| `SettingsRepository` | Einstellungen laden und speichern |
| `RequestRepository` | Anträge, Statusereignisse und PDF-Exportnachweise |
| `CalendarRepository` | Schulferien laden und ersetzen |
| `BackupRepository` | Neue Sicherung erstellen und Datenbank wiederherstellen |
| `MigrationRepository` | Legacy-Import-Batch atomar anwenden |
| `ApplicationRepository` | Zusammengesetzter Port für die API |
| `PdfFileRepository` | PDF-Bytes auf einen neuen Dateipfad schreiben und bei fehlgeschlagenem DB-Commit entfernen |

`RequestRepository` deckt auch den Statusverlauf und PDF-Exportnachweise ab;
ein separates `HistoryRepository` existiert nicht und wird nicht benötigt.
`SchoolHolidayCalendarParser` ist ein eigener Application-Port, aber kein
Repository: Er validiert und normalisiert KMK-ICS-Eingaben, bevor die API die
Ferien über `CalendarRepository` persistiert.

`crates/storage::SqliteRepositoryAdapter` implementiert die SQLite-Ports;
`crates/storage::Database` kapselt darunter Verbindung, Schema, Migrationen
und Transaktionen, implementiert aber selbst keine Repository-Ports.
`crates/storage::PdfFileStorage` implementiert `PdfFileRepository` für das
Dateisystem und `crates/storage::SchoolHolidayIcsParser` implementiert den
Parser-Port. Repositoryfehler werden an der API-Grenze in einen API-Fehler
übersetzt; die Storage-Fehlerart wird nicht durch die Use Cases geleakt.
`src-tauri/src/main.rs` öffnet und hält `SqliteRepositoryAdapter` und übergibt
ihn an API-Use-Cases. Commands führen weder SQL noch CRUD-Repository-Operationen
direkt aus. Für den Ablageort von Sicherheitskopien liest Tauri den
Datenbankpfad über `SqliteRepositoryAdapter::path()` für Backup- und
Migrationssicherungen; die Sicherungsdateien selbst werden von den Storage-
und Migration-Adaptern angelegt.

Zusammengehörige Änderungen verwenden SQLite-Transaktionen. Insbesondere
werden Antrag, AZA-Daten, initiales Statusereignis und ein optionaler
Exportnachweis beim Erstellen gemeinsam geschrieben. Scheitert der optionale
Exportnachweis, wird auch der Antrag zurückgerollt. Auch Statuswechsel,
Schulferien-Import, Legacy-Import und Schema-Upgrades werden transaktional
ausgeführt.

## Datenbank-Backup und Restore

Backup und Restore sind explizite Application-Use-Cases über
`BackupRepository`, keine regulären CRUD-Ausnahmen für Tauri Commands. Storage
erstellt eine neue SQLite-Sicherung, validiert Schema-Version und Integrität
und überschreibt kein vorhandenes Ziel. Ein Restore prüft die Sicherung vor
Änderungen, erstellt zuerst eine Sicherheitskopie des Live-Stands und stellt
bei einem Fehler den vorherigen Stand wieder her. Nach dem Einspielen werden
ältere unterstützte Schemas migriert und die SQLite- sowie
Fremdschlüsselintegrität geprüft.

Tauri öffnet den Dateidialog und bestimmt über den Adapterpfad den Ordner für
die Sicherheitskopie. Der Restore läuft anschließend über API und
`BackupRepository`; die Commands führen kein SQL aus. Nach erfolgreichem
Restore lädt die API den neuen State und gibt ihn an die Oberfläche zurück.

## Settings Architecture

Im Desktopbetrieb lädt `load_state` die gespeicherten Settings über
`SettingsRepository`. `api` bildet sie in `SettingsDto` für die Oberfläche ab.
Beim Speichern prüft die API unter anderem die positive Anspruchsgröße, genau
sieben Wochentage mit mindestens einem Arbeitstag, sieben Berufsschulwerte im
Bereich 0–2 und ein bekanntes Bundesland. Anschließend lädt sie das bisherige
`UserSettings`-Modell, ändert nur die durch das DTO bearbeitbaren Felder und
speichert es über den Port zurück. Dadurch bleiben nicht durch das DTO
repräsentierte Settings wie Kalenderfarben und der gespeicherte Exportpfad
erhalten.

`UserSettings` und seine Defaults liegen als Application-Datenmodell in
`crates/application/src/settings.rs`; Serialisierung und konkrete
SQLite-Operationen liegen in `crates/storage`. Ein Fehler beim Laden oder
Speichern wird über `Result` zurückgegeben. Ein noch nicht gespeicherter
Datensatz wird als `None` dargestellt; die UI kann Defaults anzeigen, ohne
einen fehlgeschlagenen Lesezugriff mit einem leeren Erfolgswert zu verwechseln.
Die separate Browser-Vorschau verwendet versionierte `localStorage`-Modelle
und ist nicht die Persistenzquelle der Desktop-App.

## DTOs und Datenmodelle

Die DTOs sind einfache Grenzdatentypen ohne Geschäftslogik. Die serialisierbaren
Tauri-Eingaben und -Ergebnisse für die Urlaubsberechnung
(`VacationCalculationInputDto` und `VacationCalculationOutputDto`) liegen in
`crates/api`; Tauri verwendet sie direkt als IPC-Vertrag. Tauri-spezifische
Antworten wie `RestoreOutput`, `MigrationSelection` und `DiagnosticsInfo`
bleiben in `src-tauri`. Die API enthält außerdem UI-DTOs (`SettingsDto`,
`RequestDto`, `StateDto`) und Eingabeformen wie `CreateRequestInput`. Sie bildet
diese auf Application-Modelle wie `UserSettings`, `DraftRequest` und
`StoredRequest` ab. Die Domain-Modelle tragen Statusregeln und fachliche
Berechnung; die Storage-Schicht bildet den persistierten Settings-Datensatz
über `SettingsRow` auf `UserSettings` ab.

Die Abbildungen unterscheiden sich gezielt: Das UI verwendet z. B.
Bundesland-Anzeigenamen und Wochentagslisten, während die Application Codes
und Masken speichert. Die Berechnungs-API überschreibt fachliche
Transportwerte mit gespeicherten Settings und dem geladenen Kontostand.
Validierung liegt in API, Application/Domain und Storage, nicht in den
DTO-Typen. Es gibt keine zusätzliche parallele Command-/Query-DTO-Schicht, da
dafür im aktuellen Datenfluss kein eigener Vertrag erforderlich ist.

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
Fachregeln vermieden. Der technische Wertebereich ist beidseitig `u32`
(`0` bis `4.294.967.295` Halbtagseinheiten); die UI-Grenzfallprüfung akzeptiert
den Maximalwert exakt und lehnt den nächsten vollen Tag ab, während die API
denselben Maximalwert als Einstellung speichert.

`holidays` liefert Offline-Feiertagsregeln. Der ICS-Parser in `storage`
validiert Quelldaten, Datumstypen, Bundesland und Zeitraum und gibt
Ferienzeiträume an die API zurück. Die Application-Schicht verbindet diese
Daten mit Feiertagsfakten zu Kalenderfakten; die Domain kennt weder ICS noch
die Herkunft der Daten und wendet ausschließlich die fachlichen Urlaubsregeln
an. ICS-Enddaten bleiben exklusiv.

Der ICS-Import prüft Dateigröße und UTF-8 in der API, parst und validiert die
KMK-Ereignisse über den Application-Port und persistiert nur vollständig
validierte Kalender. Doppelte Ferienzeiträume im Feed werden zurückgewiesen;
die Storage-Implementierung prüft Duplikate zusätzlich, bevor sie die
Transaktion startet. Pro Bundesland werden Quelle und Ferienzeiträume atomar
ersetzt. Ein erneuter Import erzeugt deshalb keine doppelten Ferienzeilen;
ein fehlerhafter oder duplizierter Import lässt den vorherigen Kalender
unverändert.

## Request Lifecycle

### Request History

`App.tsx` lädt im Desktopbetrieb den `DesktopState` einmal über
`store.ts → load_state → api::load_state`. Die API liest Anträge, Statusereignisse
und letzte Exportnachweise über `RequestRepository`; gelöschte Anträge werden
getrennt an die Oberfläche geliefert. `HistoryView` wählt die aktive Liste,
und `history.ts` filtert nach Jahr und Status sowie sortiert absteigend nach
Startdatum. `requests.ts` liefert Request-Typen und Datenkonvertierungen;
Statuswechsel werden dort nicht erzeugt.
Für leere Filterergebnisse zeigt die Ansicht einen passenden Leerzustand.

Nach Statuswechsel und Export übernimmt `App.tsx` ausschließlich das vom
Backend zurückgegebene Request-DTO (`applyRequestUpdate` /
`applyDeletedUpdate`). Import und Wiederherstellung ersetzen den lokalen
DesktopState mit dem Backend-Ergebnis. Frontend-Statusprüfungen steuern nur
die angebotenen UI-Aktionen; der API-/Domain-Use-Case bleibt maßgeblich.
In der Browser-Vorschau sind Statusänderungen deaktiviert: Sie schreibt keine
Statuswechsel und kann keine Desktop-Statusregeln umgehen.

### Erstellen und Exportieren

- Die API validiert Kennung, Zeitraum, AZA-Tage und gespeicherte Berechnungs-
  grundlagen und berechnet den Verbrauch serverseitig erneut.
- Der erwartete Verbrauch aus der Vorschau muss mit dem Backend-Ergebnis
  übereinstimmen, andernfalls wird nichts gespeichert.
- Antrag, AZA-Daten und Anfangsstatus `Draft` werden zusammen geschrieben.
  Beim PDF-Erstantrag werden Draft, Statusereignisse und Exportnachweis in
  derselben Transaktion geschrieben.
- Ein späterer PDF-Export eines gespeicherten Antrags berechnet dessen
  PDF-Daten anhand des gespeicherten Antrags erneut. Der PDF-Inhalt wird auf
  einem neuen lokalen Pfad gespeichert; SQLite hält Pfad, Zeit und optional
  SHA-256 als Nachweis fest.
- Beim PDF-Erstantrag berechnet die API den Verbrauch einmal und leitet
  dasselbe Berechnungsergebnis an die PDF-Aufbereitung weiter. Die API schreibt
  die PDF-Datei über `PdfFileRepository` und legt Antrag samt Exportnachweis
  atomar an. Scheitert der DB-Commit, wird die neu geschriebene Datei entfernt;
  kann auch das Entfernen nicht ausgeführt werden, meldet der Fehler den Pfad.
- Bei einem späteren Export werden PDF-Datei und Exportnachweis ebenfalls
  über einen API-Use-Case koordiniert. Ein DB-Fehler entfernt die neu
  geschriebene Datei; ein vorhandenes Ziel wird nie überschrieben.

### Statusübergänge

Jeder persistente Statuswechsel läuft über `change_request_status` und wird in
der API durch `domain::validate_transition` geprüft. Die Storage-Implementierung
prüft den Übergang innerhalb der SQLite-Transaktion nochmals als
Integritätsbarriere. `src/store.ts` ruft den Tauri-Command auf und übernimmt
erst dessen Ergebnis. Die Browser-Vorschau erlaubt keine Statusänderungen, da
sie keinen Rust-Use-Case bereitstellt.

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

1. Tauri orchestriert nur Dateidialog und Command-Aufruf.
2. Der API-Use-Case lädt gespeicherte Einstellungen und Requestdaten über
   Repository-Ports. Für einen neuen Antrag berechnet er den Urlaub einmal;
   `application::prepare_request_pdf_from_calculation` erzeugt die PDF-Daten
   aus genau diesem Berechnungsergebnis.
3. `application::render_request_pdf` erzeugt aus PDF-Daten und eingebetteter
   Vorlage die PDF-Bytes.
4. `PdfFileStorage` schreibt die Bytes auf einen neuen Dateipfad und
   überschreibt keine vorhandene Datei.
5. Beim Erstantrag schreibt die API Antrag, Statusverlauf und PDF-Nachweis
   innerhalb einer SQLite-Transaktion. Scheitert der Commit, entfernt sie die
   neu erzeugte Datei; falls das Entfernen scheitert, nennt die Fehlermeldung
   den Pfad und beide Fehler.
6. Beim Export eines gespeicherten Antrags berechnet die API aus gespeicherten
   Daten erneut, prüft den Verbrauch gegen den gespeicherten Antrag und
   speichert danach Datei und Exportnachweis über denselben Use-Case-/Port-
   Ablauf. SQLite speichert Pfad, Zeit und optional SHA-256, nicht die PDF-
   Bytes.

PDF-Aufbereitung, Template-Rendering, Dateischreiben und SQLite-Nachweis liegen
damit in getrennten Application-/Infrastructure-Verantwortlichkeiten. Tauri
dupliziert keine Urlaubsberechnung.

## Legacy Migration

`crates/migration` liest unterstützte Legacy-Dateien zunächst lesend ein und
liefert eine Vorschau mit Hash, Datensatzanzahlen und Problemen. Beim Commit
werden Hash und Importbedingungen erneut geprüft. Quelldatei und Datenbank
werden vor der Übernahme gesichert. `MigrationRepository::apply_legacy_import`
schreibt den Batch transaktional und verhindert doppelte Übernahmen über die
Migrationskennung. Nach dem Import gleicht die API Anträge und Jahressummen mit
dem erwarteten Batch ab; bei Abweichungen wird die Sicherung zurückgespielt und
der Fehler gemeldet.

Ein Legacy-Settings-Import überschreibt keine vorhandenen Einstellungen.
`SqliteRepositoryAdapter::apply_legacy_import` prüft das Vorhandensein des
Settings-Datensatzes innerhalb derselben Transaktion und bricht den gesamten
Batch bei einem Konflikt ab. Die Vorschau kennzeichnet diesen Konflikt vor
dem Import.

Die Verwendung des `UserSettings`-Anwendungsmodells beim Lesen einer alten
Settings-Datei ist eine Datenmodell-Abhängigkeit der Migration und keine
Abhängigkeit normaler Settings-Use-Cases von `migration`.

## SQLite-Datenmodell und Migrationen

`crates/storage/src/database.rs` verwaltet `PRAGMA user_version`; derzeit ist
Schema-Version 2 implementiert. Jede Version wird innerhalb einer Transaktion
angewandt. Eine unbekannte neuere Version wird abgelehnt und nicht
heruntergestuft. Fremdschlüssel sind eingeschaltet; Backup-/Restore-Prüfungen
verwenden zusätzlich `PRAGMA foreign_key_check`.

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

## Fehlerbehandlung und Logging

Backend- und Repository-Aufrufe liefern Ergebnisse (`Result`); `api` übersetzt
Persistenzfehler in `ApiError`, Tauri serialisiert den Fehlertext für den
Aufrufer und der Frontend-Store wandelt fehlgeschlagene Commands in ein
explizites `{ ok: false, error }`-Ergebnis. Die Oberfläche zeigt Fehler für
Speichern, Berechnung, PDF-Export und Import an. Bei einem PDF, das bereits
geschrieben wurde, aber nicht in SQLite registriert werden konnte, entfernt der
Use Case die neu erzeugte Datei. Falls auch das Entfernen fehlschlägt, enthält
die Fehlermeldung den Dateipfad und beide Fehlerursachen.

`withErrorLog` meldet fehlgeschlagene Backend-Commands mit Befehlsnamen und
Fehlermeldung, nicht mit den übermittelten Formulardaten. Das lokale
Diagnoseprotokoll begrenzt Kontext und Nachrichtenlänge, kürzt den Home-Pfad
und rotiert die Logdatei. Protokollierungsfehler werden absichtlich nicht an
den eigentlichen Vorgang weitergereicht, damit ein Logproblem die
Antragsbearbeitung nicht blockiert; auch das Melden eines Logfehlers ist
best-effort. Die Versionsanzeige in `App.tsx` ist ebenfalls optional und lässt
die App bei einem fehlgeschlagenen Versionsaufruf weiterlaufen. Persistenz-,
Validierungs- und Exportfehler sind davon getrennt und werden dem Nutzer
gemeldet.

Die produktiven Rust-Pfade verwenden Fehlerwerte statt `unwrap`/`expect`;
die im Quellcode gefundenen `unwrap`-/`expect`-Aufrufe liegen überwiegend in
Tests. Datei- und Datenbankzugriffe geben Fehlerkontext zurück. Die
Browser-Vorschau kennzeichnet fehlerhafte gespeicherte Settings und Requests
als Fehlerzustand und ersetzt beschädigte Daten nicht als erfolgreichen
Schreibvorgang.

## Abgleich mit GitDiagram

Die zuletzt geprüfte externe GitDiagram-Generierung wurde nach dem Push vom
9. Dezember 2026 um 17:49 Uhr erstellt. Sie las 37 Quelldateien und weist 27
Komponenten sowie 35 Verbindungen aus; für 21 Verbindungen wird Evidenz
angezeigt. Der Quellcode bleibt maßgeblich. Die damalige Grafik führt `Repository ports` und
`SQLite database` weiterhin als getrennte Knoten, zeigt aber keinen eigenen
`SqliteRepositoryAdapter` und ordnet die Implementierung nur allgemein
`storage` zu. GitDiagram aktualisiert sich nicht automatisch bei lokalen
Quellcodeänderungen; bekannte Unterschiede beziehungsweise
Interpretationsgrenzen:

| GitDiagram-Aussage/Abdeckung | Tatsächlicher Quellcode | Einordnung |
|---|---|---|
| Die generierte Grafik enthält `Repository ports` und `SQLite database`, stellt aber weder den expliziten Adapter noch dessen Delegation zur Datenbank dar; die Port-Implementierung ist nur allgemein `storage` zugeordnet. | API-Use-Cases greifen über Application-Ports zu; `SqliteRepositoryAdapter` implementiert Request-, Settings-, Calendar-, Backup- und Migration-Ports und delegiert SQL an `Database`. | Das versionierte Mermaid-Diagramm zeigt Adapter, Datenbankkomponente, Ports und Composition-Root-Verbindungen getrennt. Es gibt kein separates History-Repository. |
| Der ICS-Knoten verweist jetzt auf `crates/storage/src/school_ics.rs`; ein eigener Parser-Port ist nicht als separates Diagramm-Element dargestellt. | Der Parser implementiert `SchoolHolidayCalendarParser` aus `crates/application/src/calendar.rs`. Feiertagsregeln bleiben in `crates/holidays`; die Domain wertet Kalenderfakten aus. | Die Zuordnung zur Infrastructure stimmt. Die versionierte Mermaid-Quelle macht den Parser-Port und dessen Implementierung explizit. |
| PDF-Dateispeicher und SQLite sind als Komponenten sichtbar; die Metadatentabelle `export_records` ist nicht als eigene Komponente aufgeführt. | PDF-Bytes liegen im Dateisystem; `export_records` speichert Pfad, Zeit und optionalen Hash in SQLite. Der Renderer liegt in `crates/application`. | `docs/architecture.md` zeigt Dateiadapter, Repository-Port und Metadatentabelle separat. |
| Die Backup-Verbindung ist dargestellt, aber nicht die Integritätsprüfungen und der Rollback-Ablauf. | Storage validiert Schema, SQLite- und Fremdschlüsselintegrität; Restore erstellt vorab eine Sicherheitskopie und stellt sie bei Fehlern wieder her. | Das versionierte Mermaid-Diagramm und diese Dokumentation enthalten die detaillierte Sicherungs- und Restore-Semantik. |
| Die Grafik stellt Frontend-History und Rust-Statusregeln dar, differenziert den Browsermodus aber nicht als eigenen Datenfluss. | Desktop-Statuswechsel gehen über den Tauri-Command zum Rust-Use-Case; die Browser-Vorschau kann Status nicht ändern. | UI-Aktionsfilter sind keine Vertrauensgrenze; Domain und Storage validieren Übergänge. |

`docs/architecture.md` enthält die versionierte Mermaid-Quelle für die
Architekturübersicht. Die oben beschriebene externe GitDiagram-Generierung ist
ein Snapshot und enthält die aktuellen lokalen Änderungen noch nicht.
GitDiagram speichert seine Darstellung extern und aktualisiert sie nicht
automatisch bei lokalen Quellcodeänderungen oder einem Git-Push. Nach
Veröffentlichung dieser Änderungen muss die externe Ansicht erneut generiert
und geprüft werden. Die automatisch erzeugte Darstellung ist ergänzend; sie
ersetzt weder die versionierte Mermaid-Quelle noch diese Ist-Dokumentation.

## Testabdeckung und Qualitätssicherung

Tests sind in den jeweiligen Rust-Crates als Unit-Tests abgelegt. Kritische
Bereiche enthalten Tests für Statusübergänge, Halbtagseinheiten,
Berechnungsregeln, PDF-Daten, SQLite-Upgrades und -Transaktionen,
Sicherungen/Wiederherstellung einschließlich Fremdschlüsselverletzungen,
duplizierte Schulferienimporte sowie idempotente und abgleichgesicherte
Legacy-Imports. Neue Regressionstests prüfen, dass ein
PDF-Erstantrag genau eine Request-/Export-Transaktion verwendet, bei
fehlgeschlagenem Commit die neu geschriebene PDF entfernt wird und ein
erfolgreicher Export Request, Statusverlauf und PDF-Metadaten gemeinsam
aktualisiert. Weitere Tests prüfen, dass die API archivierte Anträge nur in
den vorherigen Status wiederherstellt. Ein instrumentierter
Coverage-Prozentsatz wird nicht generiert.

Bei der aktuellen Prüfung bestanden 105 Rust-Unit-Tests und 57 Node-Tests;
Rust-Doc-Tests wurden ebenfalls erfolgreich ausgeführt (derzeit ohne
Doc-Testfälle).

Im App-Repository:

```sh
npm ci
npm run tauri dev
npm run build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace
```

`npm run build` führt TypeScript-Prüfung und Vite-Produktionsbuild aus. Die
Node-Unit-Tests liegen im übergeordneten Arbeitsordner und werden dort mit
`npm test` ausgeführt; sie sind nicht Teil des App-Crate-Workspaces. Im
App-Repository gibt es derzeit kein separates ESLint-Script. Ein eigener
Integrationstestlauf und instrumentierte Coverage sind nicht eingerichtet;
kritische Rust-Datenflüsse werden durch Unit- und Tauri-Command-Tests
abgedeckt. Bei der letzten lokalen Prüfung bestanden alle 57 Node-Tests.
