# Release-Checkliste 2.0.1

## A. Zusammenfassung

- Repository-Qualitaetspruefung fuer Release 2.0.1 durchgefuehrt.
- Keine reproduzierbaren P0/P1-Regel- oder Persistenzfehler gefunden.
- Projekt-, Tauri- und Paketversionen auf 2.0.1 angehoben.
- GitHub Actions um einen separaten Test-Job mit Rust- und Frontend-Pruefungen erweitert.
- macOS-App-Bundle und DMG fuer 2.0.1 erstellt.

## B. Testergebnisse

| Pruefung | Ergebnis |
|---|---|
| `cargo test --workspace` | 105 Rust-Tests erfolgreich, 0 fehlgeschlagen |
| JavaScript-Tests `npm test` | 57 Tests erfolgreich, 0 fehlgeschlagen |
| `npm ci` | erfolgreich |
| `npm run check:types` | erfolgreich |
| `npm run build` | erfolgreich |
| `cargo fmt --all --check` | erfolgreich |
| `cargo clippy --workspace --all-targets -- -D warnings` | erfolgreich |

Die Frontend-Tests liegen im aeusseren Arbeitsordner und sind nicht Bestandteil
des GitHub-Repositorys. Die angefragte vollstaendige Abdeckung aller Grenzfaelle
wurde nicht nachgewiesen.

## C. Plattformen

### macOS

- Tauri-App-Build erfolgreich.
- App-Bundle unter `target/release/bundle/macos/Urlaubstool.app` vorhanden.
- Ad-hoc-Signatur wurde mit `codesign --verify --deep --strict` geprueft.
- DMG: `target/release/bundle/dmg/Urlaubstool_2.0.1_arm64.dmg`
- SHA-256: `00ebd169dd283c9c8ae40e88c25463eb349e15634b6ede707d2a4f770bb06107`
- Direkt gestartetes App-Bundle lief erfolgreich und wurde nach der Startpruefung beendet.
- Installer-Installation in einer getrennten sauberen Testumgebung: nicht ausgefuehrt.

### Windows

- x86_64-Cross-Compile der Release-Executable erfolgreich.
- NSIS-Installer in einer lokalen Ubuntu/Lima-VM erfolgreich paketiert.
- Installer: `Urlaubstool_2.0.1_x64-setup.exe`
- SHA-256: `a0079274473012e3aae77168a0a74569d1332bbd639fa50ddb35be771a5d56ad`
- Windows-PE/Nullsoft-Installer-Format und Archivintegritaet erfolgreich geprueft.
- Nativer Windows-Build und Installationstest sind nicht ausgefuehrt.

Bekannte Einschraenkungen:

- Der macOS-NSIS-Compiler scheitert mit `std::bad_alloc`; die Paketierung wurde
  stattdessen in Linux mit der urspruenglichen Tauri-Update-Erkennung ausgefuehrt.
- Die macOS-Installer sind ad-hoc signiert, nicht mit einem Entwicklerzertifikat.
- Bestehende Benutzerdaten wurden nicht geaendert.

## D. Versionierung

- Alte Projektversion: `2.0.0`
- Neue Projektversion: `2.0.1`
- Geaenderte Versionsdateien:
  - `Cargo.toml` und `Cargo.lock`
  - `package.json` und `package-lock.json`
  - `src-tauri/tauri.conf.json`
  - `package.json` im aeusseren Arbeitsordner
- Aktualisierte Release-Dokumentation:
  - `README.md`
  - `docs/installation.md`
  - `PATCHNOTES.md`

## E. Offene Probleme

- Kein nativer Windows-Build und kein Windows-Installations- und Starttest durchgefuehrt.
- Keine saubere macOS-Testumgebung fuer einen separates Installationstest eingerichtet.

## F. Release-Freigabe

**NOT RELEASE READY**

Begruendung: Der geforderte native Windows-Build und die Installationspruefungen
stehen noch aus. Ein erfolgreicher Cross-Build ersetzt diese Pruefungen nicht.
