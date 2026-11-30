# Worklog

Local-first Rust-CLI zum Verwalten von Spaces, Projekten, Tasks und Zeiteinträgen.
Dataverse ist eine optionale Integration zum Synchronisieren und Importieren.

## Installation

### Direkt mit mise

Nach einem GitHub Release wird die Binary ohne Klonen des Repositories und ohne
Cargo global über mise installiert:

```bash
mise use -g github:klab365/worklog@latest
worklog --help
```

Falls der Eintrag bereits in der globalen mise-Konfiguration steht, installiert
folgender Befehl die konfigurierte Version:

```bash
mise install github:klab365/worklog@latest
```

Worklog kann ohne externe Verbindung lokal genutzt werden:

```bash
worklog project create "Kundenprojekt"
worklog task create --project 1 "Implementierung"
worklog add --project 1 --task 1 --date 2026-09-01 --hours 3 --description "Arbeit"
worklog week
worklog list
```

Spaces trennen Arbeitskontexte. Der Space `default` wird automatisch angelegt
und verwendet standardmäßig `local` – Projekte, Tasks und Zeiteinträge bleiben
lokal, ohne Anmeldung oder Remote-Sync. Weitere Spaces kannst du separat
konfigurieren. Dataverse-Standardeinstellungen werden beim Auswählen des
Providers ergänzt:

```bash
worklog space create konplan Konplan
worklog --space konplan config set provider dataverse
worklog --space konplan config set environmentUrl https://<eureorg>.crm4.dynamics.com
worklog --space konplan login # alternativ: login --device-code
worklog --space konplan pull
```

Dataverse ist optional. Lokale Projekte und Tasks können ohne Dataverse-ID
verwendet werden; mit `--dataverse-id` lassen sie sich für den Sync verknüpfen.
`worklog pull` importiert Zeiteinträge und legt lokale Projekt-/Taskdatensätze
dazu an.

`worklog list` und `worklog week` geben eine Tabelle aus, die sich an die Breite
des Terminals anpasst und die neuesten Einträge zuerst zeigt.
`worklog week --calendar` zeigt eine Wochenübersicht mit gestapelten Tages-Spalten
und Tagessummen. Datumsargumente wie bei `worklog add --date`, `worklog week`
oder `worklog pull` akzeptieren neben `YYYY-MM-DD` auch Kurzformen wie `01.09.`,
`gestern`, `Montag` oder `+2`.

### Entwicklung

```bash
mise trust
mise install
cargo run -- --help
```

`cargo run` startet die `worklog`-Binary:

```bash
cargo run -- project list
cargo run -- task list
cargo run -- week
cargo run -- sync --dry-run
```

Für einen Release-Build:

```bash
cargo build --release
./target/release/worklog --help
```

Die Anwendung verwendet plattformübliche Verzeichnisse (unter Linux):

- `~/.config/worklog/config.json` – Space- und Provider-Konfiguration
- `~/.local/share/worklog/worklog.sqlite3` – Spaces, Projekte, Tasks und Zeiteinträge
- `~/.local/share/worklog/token_cache.json` – Token-Cache des `default`-Spaces; weitere Spaces haben eigene Caches

Diese Pfade werden auf Linux, macOS und Windows gleichermaßen unter dem
jeweiligen Home-Verzeichnis verwendet. Beim ersten Start werden vorhandene
Dateien aus `~/.psa-tool/` in die neuen Verzeichnisse kopiert, sofern dort noch
keine Zieldateien existieren. Die alte Ablage bleibt als Sicherheitskopie erhalten.

## Qualitätssicherung

Jeder Pull Request führt die Rust-Prüfung aus. Lokal entspricht das:

```bash
mise run check
```

Dies prüft Formatierung, Clippy, Tests, Release-Build und Whitespace im Diff.
