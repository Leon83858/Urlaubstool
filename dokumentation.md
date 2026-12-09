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
| Kalenderdaten | Rust-Feiertagsregeln, ICS-Parser |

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

## Fehlerbehandlung und Logging

Backend- und Repository-Aufrufe liefern Ergebnisse (`Result`); `api` übersetzt
Persistenzfehler in `ApiError`, Tauri serialisiert den Fehlertext für den
Aufrufer und der Frontend-Store wandelt fehlgeschlagene Commands in ein
explizites `{ ok: false, error }`-Ergebnis. Die Oberfläche zeigt Fehler für
Speichern, Berechnung, PDF-Export und Import an. Bei einem PDF, das bereits
geschrieben wurde, aber nicht mehr in SQLite registriert werden konnte, enthält
die Fehlermeldung den Dateipfad; die Datei wird nicht stillschweigend entfernt.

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

GitDiagram stellt aktuell eine automatisch erzeugte Übersicht mit 29
Komponenten und 37 Verbindungen dar (Stand 9. Dezember 2026, 13:01 Uhr;
24 Verbindungen mit ausgewiesener Evidenz). Der Quellcode bleibt maßgeblich.
Bekannte Unterschiede beziehungsweise Interpretationsgrenzen:

| GitDiagram-Aussage/Abdeckung | Tatsächlicher Quellcode | Einordnung |
|---|---|---|
| Die Beschreibung sagt, das Frontend validiere Settings und Request-Status. | Die UI prüft Eingaben und blendet nicht angebotene Aktionen aus (`settings.ts`, `history.ts`); maßgebliche Validierung und Statusübergänge liegen zusätzlich in `api` und `domain::validate_transition`. | UI-Prüfung ist UX-Schutz, keine Vertrauensgrenze. Das versionierte Mermaid-Diagramm benennt Backend und Domain als maßgebliche Schicht. |
| `Legacy Migration[migration.rs]` verlinkt auf `crates/application/src/migration.rs`. | Diese Datei enthält Importmodelle und `MigrationRepository`; Parsing, Vorschau, Sicherung und Commit liegen im eigenen Crate `crates/migration` (`preview.rs`, `backup.rs`, `commit.rs`). | Der automatisch gezeichnete Knoten lässt die Crate-Grenze verschwimmen. `docs/architecture.md` zeigt `migration` separat. |
| Die Grafik zeigt Verbindungen wie „uses database“ und „implemented by storage“. | `src-tauri` hängt direkt von `storage` ab; `storage` implementiert die Application-Ports. `api` hat keine normale Storage-Abhängigkeit. | Die automatische Grafik zeigt Beziehungen, unterscheidet aber nicht überall sicher zwischen Compile-Time-Abhängigkeit und Laufzeit-Datenfluss. Das versionierte Mermaid-Diagramm kennzeichnet diese Pfeilarten explizit. |
| Browser-Vorschau und ihr `localStorage` sind im erzeugten Komponentenbild nicht vollständig sichtbar. | Die Browser-Vorschau ist eine alternative UI-Demonstration; die persistente Desktop-App nutzt SQLite über Tauri. | Kein fehlender Backend-Baustein; im versionierten Diagramm als Browser-Storage ausgewiesen. |

`docs/architecture.md` enthält die versionierte Mermaid-Quelle für die
Architekturübersicht. GitDiagram speichert seine generierte Darstellung
extern und aktualisiert sie nicht automatisch bei einem Git-Push. Zum
Aktualisieren nach einem Push die Repository-Seite
<https://gitdiagram.com/leon83858/urlaubstool> öffnen, **Regenerate** wählen
und warten, bis **Diagram ready** erscheint. Generierungszeit, Komponenten-
und Verbindungszahl anschließend gegen den Quellcode prüfen. Die automatisch
erzeugte Darstellung ist ergänzend; sie ersetzt weder die versionierte
Mermaid-Quelle noch diese Ist-Dokumentation.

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
npm ci
npm run tauri dev
npm run build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p urlaubstool-app
```

`npm run build` führt TypeScript-Prüfung und Vite-Produktionsbuild aus. Die
Node-Unit-Tests liegen im übergeordneten Arbeitsordner und werden dort mit
`npm test` ausgeführt; sie sind nicht Teil des App-Crate-Workspaces. Im
App-Repository gibt es derzeit kein separates ESLint-Script. Ein eigener
Integrationstestlauf und instrumentierte Coverage sind nicht eingerichtet;
kritische Rust-Datenflüsse werden durch Unit- und Tauri-Command-Tests
abgedeckt.
