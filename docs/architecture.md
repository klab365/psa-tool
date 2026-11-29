# Architektur

Die Anwendung wird über `src/bootstrap.rs` zusammengesetzt. Die CLI übersetzt Argumente in Mediator-Commands; Anwendungs-Handler verwenden Ports aus `src/application/ports/` statt SQLite- oder HTTP-APIs direkt aufzurufen.

## Persistenz

`TimeEntryRepository` kapselt lokale CRUD-Operationen, `SyncStateRepository` die Speicherung von Sync-Ergebnissen. `src/adapters/outbound/sqlite/` implementiert beide Ports. SQLite-Schemaänderungen laufen über `PRAGMA user_version`; bestehende Datenbanken werden beim Öffnen migriert. Projekte, Tasks und Zeiteinträge gehören jeweils zu genau einem Space. Projekte und Tasks sind immer lokale Entitäten; ihre optionale `dataverse_id` verbindet sie bei Bedarf mit Dataverse. Zeiteinträge speichern lokale Projekt-/Task-Referenzen und die optionalen Provider-IDs für den Sync. Remote-IDs für Zeiteinträge sind nach Space und Provider geschlüsselt. Die Migration ordnet bestehende Einträge und `remote_id`-Werte verlustfrei dem Space `default` und dem Provider `dataverse` zu und legt aus vorhandenen Projekt-/Taskwerten lokale Entitäten an. Das Fachmodell in `src/model.rs` enthält keine SQLite-Typen.

## Spaces

Spaces isolieren Projekte, Tasks, Zeiteinträge und Dataverse-Verbindungen. `activeSpace` in der Konfiguration bestimmt den CLI-Standard; `--space <id>` überschreibt ihn für einen Aufruf. Der aktive Space wird dauerhaft mit `worklog --use-space <id>` oder `worklog space use <id>` gewechselt. Spaces werden außerdem über `worklog space create <id> <name>`, `worklog space list` und `worklog space current` verwaltet. IDs bestehen aus Kleinbuchstaben, Ziffern und Bindestrichen.

Lokale Projekte und Tasks werden über `worklog project create/list/update/delete` und `worklog task create/list/update/delete` verwaltet. Tasks gehören zu einem Projekt. `worklog add --project <lokale-id> --task <lokale-id>` verknüpft einen Zeiteintrag mit lokalen Entitäten. Optional angegebene Dataverse-IDs werden für den Sync verwendet; ohne diese IDs bleiben Projekt und Task lokal. Pull legt lokale Entitäten für bisher unbekannte Dataverse-Projekte und -Tasks an. Verwendete Projekte oder Tasks können nicht gelöscht werden.

Die Konfiguration speichert `activeSpace` global und Provider sowie Optionen unter `spaces.<id>`. Ein Space kann seinen Provider mit `worklog --space konplan config set provider dataverse` festlegen; seine Verbindungswerte liegen unter `spaces.<id>.options`, z. B. `worklog --space konplan config set environmentUrl <URL>`. Spaces erben keine Zugangsdaten, Resource-IDs oder Mappings voneinander. Alte flache Dataverse-Felder und `spaces.<id>.dataverse` werden beim Laden migriert. Der Token-Cache liegt im plattformüblichen lokalen Datenverzeichnis; andere Spaces erhalten jeweils einen eigenen Cache. Vorhandene Dateien aus `~/.psa-tool` werden beim ersten Start in die neuen Konfigurations- und Datenverzeichnisse kopiert, die alte Ablage bleibt als Sicherung erhalten.

## Provider

`TimeEntryProvider` definiert Push und Pull; `ProjectTaskLookup` beschreibt die optionale Suche nach providerneutralen Projekten und Tasks; `ProviderAdministration` kapselt Login, Logout und Verbindungsdiagnose; `ProviderDiscovery` kapselt optionale Metadatenabfragen. Diese getrennten Ports halten die Sync-Schnittstelle klein. `src/adapters/outbound/dataverse/` implementiert diese Ports und enthält das Dataverse-spezifische Mapping für Sync, Pull, Lookups und Metadatenabfragen. Derzeit ist ausschließlich `dataverse` registriert; weitere Provider werden nicht unterstützt.

Jeder Space speichert seinen Provider und die zugehörigen Optionen zusammen. `worklog --space konplan config set provider dataverse` speichert die Auswahl dauerhaft; `worklog --space konplan config set environmentUrl <URL>` schreibt in dessen Provider-Optionen.

```json
{
  "activeSpace": "default",
  "spaces": {
    "default": {
      "provider": "dataverse",
      "options": {
        "tenantId": "",
        "clientId": "...",
        "environmentUrl": "",
        "resourceId": "",
        "mapping": {}
      }
    },
    "konplan": {
      "provider": "dataverse",
      "options": {
        "tenantId": "...",
        "environmentUrl": "https://...",
        "mapping": {}
      }
    }
  }
}
```

`--space konplan` wählt Daten, Provider-Optionen und Token-Cache dieses Spaces. Bestehende flache Dataverse-Konfigurationen und `defaultProvider` werden beim Laden in `spaces.default` migriert; bestehende `spaces.<id>.dataverse`-Optionen werden nach `spaces.<id>.options` migriert. Unbekannte Provider werden abgelehnt.

## Einen Provider ergänzen

Ein neuer Provider benötigt eine Implementierung des `TimeEntryProvider`-Ports und eine Registrierung im Bootstrap. Falls er Projekt-/Task-Suche anbietet, implementiert er zusätzlich `ProjectTaskLookup`. Provider-spezifische HTTP-Aufrufe und Remote-Mappings gehören in den Adapter; Use Cases koordinieren Provider und Repository. Sync-State-Operationen verwenden `ProviderRemoteId`, sodass gleiche Remote-IDs verschiedener Provider getrennt bleiben. Neue Provider benötigen zusätzlich passende Konfiguration und Adaptertests.
