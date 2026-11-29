//! Command handlers for local time-entry persistence.
//!
//! `medi-rs` keeps the CLI boundary separate from these use cases: commands
//! carry input data and the mediator injects the application paths needed by
//! the handlers.

use crate::{commands::AppContext, model::TimeEntry};
use medi_rs::{MediCommand, medi_handler, medi_module};

#[derive(MediCommand)]
#[medi_command(return_type = i64, error_type = String)]
pub struct CreateTimeEntry {
    pub entry: TimeEntry,
}

#[derive(MediCommand)]
#[medi_command(return_type = (), error_type = String)]
pub struct RemoveTimeEntry {
    pub id: i64,
}

#[derive(MediCommand)]
#[medi_command(return_type = (), error_type = String)]
pub struct RestoreTimeEntry {
    pub id: i64,
}

#[derive(MediCommand)]
#[medi_command(return_type = Vec<TimeEntry>, error_type = String)]
pub struct ListTimeEntries {
    pub from: Option<String>,
    pub to: Option<String>,
    pub include_deleted: bool,
}

#[derive(MediCommand)]
#[medi_command(return_type = TimeEntry, error_type = String)]
pub struct GetTimeEntry {
    pub id: i64,
}

#[derive(MediCommand)]
#[medi_command(return_type = (), error_type = String)]
pub struct UpdateTimeEntry {
    pub id: i64,
    pub entry: TimeEntry,
}

pub(crate) fn resolve_local_references(
    context: &AppContext,
    entry: &mut TimeEntry,
    create_missing: bool,
) -> Result<(), String> {
    let mut project = match entry.local_project_id {
        Some(id) => Some(
            context
                .project_tasks
                .get_project(id)?
                .ok_or_else(|| format!("Local project #{id} not found in this space"))?,
        ),
        None => None,
    };
    let mut task = match entry.local_task_id {
        Some(id) => Some(
            context
                .project_tasks
                .get_task(id)?
                .ok_or_else(|| format!("Local task #{id} not found in this space"))?,
        ),
        None => None,
    };

    if let Some(task) = &task
        && let Some(task_project_id) = task.project_id
    {
        if project
            .as_ref()
            .is_some_and(|project| project.id != task_project_id)
        {
            return Err("Task does not belong to the selected local project".into());
        }
        if project.is_none() {
            project = Some(
                context
                    .project_tasks
                    .get_project(task_project_id)?
                    .ok_or_else(|| {
                        format!("Local project #{task_project_id} not found in this space")
                    })?,
            );
        }
    }

    if project.is_none() && (entry.project_id.is_some() || entry.project_name.is_some()) {
        let projects = context.project_tasks.list_projects()?;
        let existing = match entry.project_id.as_deref() {
            Some(remote_id) => projects
                .iter()
                .find(|project| project.dataverse_id.as_deref() == Some(remote_id)),
            None => projects.iter().find(|project| {
                project.dataverse_id.is_none()
                    && Some(project.name.as_str()) == entry.project_name.as_deref()
            }),
        };
        project = match existing {
            Some(project) => Some(project.clone()),
            None if create_missing => Some(
                context.project_tasks.create_project(
                    entry
                        .project_name
                        .as_deref()
                        .or(entry.project_id.as_deref())
                        .unwrap_or("Unnamed project"),
                    entry.project_id.as_deref(),
                )?,
            ),
            None => None,
        };
    }
    if let Some(project) = &project {
        entry.local_project_id = Some(project.id);
        entry.project_id = project.dataverse_id.clone();
        entry.project_name = Some(project.name.clone());
    }

    if task.is_none() && (entry.task_id.is_some() || entry.task_name.is_some()) {
        let tasks = context
            .project_tasks
            .list_tasks(project.as_ref().map(|project| project.id))?;
        let existing = match entry.task_id.as_deref() {
            Some(remote_id) => tasks
                .iter()
                .find(|task| task.dataverse_id.as_deref() == Some(remote_id)),
            None => tasks.iter().find(|task| {
                task.dataverse_id.is_none()
                    && task.project_id == project.as_ref().map(|project| project.id)
                    && Some(task.name.as_str()) == entry.task_name.as_deref()
            }),
        };
        task = match existing {
            Some(task) => Some(task.clone()),
            None if create_missing => Some(
                context.project_tasks.create_task(
                    project.as_ref().map(|project| project.id),
                    entry
                        .task_name
                        .as_deref()
                        .or(entry.task_id.as_deref())
                        .unwrap_or("Unnamed task"),
                    entry.task_id.as_deref(),
                )?,
            ),
            None => None,
        };
    }
    if let Some(task) = task {
        if let Some(task_project_id) = task.project_id
            && project
                .as_ref()
                .is_some_and(|project| project.id != task_project_id)
        {
            return Err("Task does not belong to the selected local project".into());
        }
        entry.local_task_id = Some(task.id);
        entry.task_id = task.dataverse_id;
        entry.task_name = Some(task.name);
    }
    Ok(())
}

#[medi_handler]
async fn create_time_entry(context: AppContext, command: CreateTimeEntry) -> Result<i64, String> {
    let mut entry = command.entry;
    resolve_local_references(&context, &mut entry, true)?;
    context.time_entries.create(&entry)
}

#[medi_handler]
async fn remove_time_entry(context: AppContext, command: RemoveTimeEntry) -> Result<(), String> {
    context
        .time_entries
        .mark_deleted(command.id)
        .map(|_| ())
        .map_err(|_| format!("Eintrag {} nicht gefunden", command.id))
}

#[medi_handler]
async fn restore_time_entry(context: AppContext, command: RestoreTimeEntry) -> Result<(), String> {
    match context.time_entries.restore(command.id) {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!("Eintrag {} ist nicht gelöscht", command.id)),
        Err(_) => Err(format!("Eintrag {} nicht gefunden", command.id)),
    }
}

#[medi_handler]
async fn list_time_entries(
    context: AppContext,
    command: ListTimeEntries,
) -> Result<Vec<TimeEntry>, String> {
    context.time_entries.list(
        command.from.as_deref(),
        command.to.as_deref(),
        command.include_deleted,
    )
}

#[medi_handler]
async fn get_time_entry(context: AppContext, command: GetTimeEntry) -> Result<TimeEntry, String> {
    context
        .time_entries
        .get(command.id)?
        .ok_or_else(|| format!("Eintrag {} nicht gefunden", command.id))
}

#[medi_handler]
async fn update_time_entry(context: AppContext, command: UpdateTimeEntry) -> Result<(), String> {
    let mut entry = command.entry;
    resolve_local_references(&context, &mut entry, true)?;
    context.time_entries.update(command.id, &entry)
}

medi_module! {
    manifest time_entries;
    commands {
        crate::commands::time_entries::CreateTimeEntry => crate::commands::time_entries::create_time_entry;
        crate::commands::time_entries::RemoveTimeEntry => crate::commands::time_entries::remove_time_entry;
        crate::commands::time_entries::RestoreTimeEntry => crate::commands::time_entries::restore_time_entry;
        crate::commands::time_entries::ListTimeEntries => crate::commands::time_entries::list_time_entries;
        crate::commands::time_entries::GetTimeEntry => crate::commands::time_entries::get_time_entry;
        crate::commands::time_entries::UpdateTimeEntry => crate::commands::time_entries::update_time_entry;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::ports::{sync_state::SyncStateRepository, time_entries::TimeEntryRepository},
        domain::remote_id::{ProviderId, ProviderRemoteId},
    };
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct InMemoryEntries(Mutex<Vec<TimeEntry>>);

    impl TimeEntryRepository for InMemoryEntries {
        fn create(&self, entry: &TimeEntry) -> Result<i64, String> {
            let mut entries = self.0.lock().map_err(|error| error.to_string())?;
            let id = entries.len() as i64 + 1;
            let mut entry = entry.clone();
            entry.id = id;
            entries.push(entry);
            Ok(id)
        }

        fn mark_deleted(&self, id: i64) -> Result<bool, String> {
            let mut entries = self.0.lock().map_err(|error| error.to_string())?;
            let before = entries.len();
            entries.retain(|entry| entry.id != id);
            Ok(entries.len() != before)
        }

        fn restore(&self, _id: i64) -> Result<bool, String> {
            Ok(false)
        }

        fn list(
            &self,
            _from: Option<&str>,
            _to: Option<&str>,
            _include_deleted: bool,
        ) -> Result<Vec<TimeEntry>, String> {
            Ok(self.0.lock().map_err(|error| error.to_string())?.clone())
        }

        fn get(&self, id: i64) -> Result<Option<TimeEntry>, String> {
            Ok(self
                .0
                .lock()
                .map_err(|error| error.to_string())?
                .iter()
                .find(|entry| entry.id == id)
                .cloned())
        }

        fn update(&self, id: i64, entry: &TimeEntry) -> Result<(), String> {
            let mut entries = self.0.lock().map_err(|error| error.to_string())?;
            let existing = entries
                .iter_mut()
                .find(|existing| existing.id == id)
                .ok_or_else(|| format!("entry {id} missing"))?;
            *existing = entry.clone();
            Ok(())
        }
    }

    fn entry() -> TimeEntry {
        TimeEntry {
            id: 0,
            space_id: "default".into(),
            work_date: "2026-09-01".into(),
            project_id: None,
            project_name: Some("Projekt A".into()),
            local_project_id: None,
            task_id: None,
            task_name: None,
            local_task_id: None,
            hours: 7.5,
            description: Some("Test".into()),
            remote_id: None,
            remote_ids: Vec::new(),
            status: "new".into(),
            entry_status: None,
            error: None,
        }
    }

    #[tokio::test]
    async fn commands_use_the_repository_port() {
        let home = tempfile::tempdir().expect("temporary home");
        let repository = Arc::new(InMemoryEntries::default());
        let mediator = crate::commands::AppMediator::new(AppContext::with_time_entry_repository(
            crate::paths::AppPaths::for_home(home.path().into()),
            serde_json::Value::Null,
            repository,
        ));

        let id = mediator
            .send(CreateTimeEntry { entry: entry() })
            .await
            .expect("entry is created in the repository");
        let stored = mediator
            .send(GetTimeEntry { id })
            .await
            .expect("entry is read from the repository");
        assert_eq!(stored.project_name.as_deref(), Some("Projekt A"));
    }

    #[tokio::test]
    async fn commands_persist_and_remove_an_entry() {
        let home = tempfile::tempdir().expect("temporary home");
        let mediator = crate::commands::AppMediator::new(AppContext::new(
            crate::paths::AppPaths::for_home(home.path().into()),
            serde_json::Value::Null,
        ));

        let id = mediator
            .send(CreateTimeEntry { entry: entry() })
            .await
            .expect("entry is created");
        let entries = mediator
            .send(ListTimeEntries {
                from: None,
                to: None,
                include_deleted: true,
            })
            .await
            .expect("entries are listed");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, id);

        mediator
            .send(RemoveTimeEntry { id })
            .await
            .expect("entry is marked as deleted");
        let entries = mediator
            .send(ListTimeEntries {
                from: None,
                to: None,
                include_deleted: false,
            })
            .await
            .expect("remaining entries are listed");
        assert!(entries.is_empty());
    }

    #[tokio::test]
    async fn edit_command_reads_and_updates_an_entry() {
        let home = tempfile::tempdir().expect("temporary home");
        let mediator = crate::commands::AppMediator::new(AppContext::new(
            crate::paths::AppPaths::for_home(home.path().into()),
            serde_json::Value::Null,
        ));
        let id = mediator
            .send(CreateTimeEntry { entry: entry() })
            .await
            .expect("entry is created");

        let mut fetched = mediator
            .send(GetTimeEntry { id })
            .await
            .expect("entry is loaded");
        fetched.hours = 4.0;
        fetched.description = Some("geaendert".into());
        mediator
            .send(UpdateTimeEntry { id, entry: fetched })
            .await
            .expect("entry is updated");

        let entries = mediator
            .send(ListTimeEntries {
                from: None,
                to: None,
                include_deleted: true,
            })
            .await
            .expect("entries are listed");
        assert_eq!(entries[0].hours, 4.0);
        assert_eq!(entries[0].description.as_deref(), Some("geaendert"));
        assert_eq!(entries[0].status, "new");
        assert!(mediator.send(GetTimeEntry { id: 999 }).await.is_err());
    }

    #[tokio::test]
    async fn list_returns_newest_entries_first() {
        let home = tempfile::tempdir().expect("temporary home");
        let mediator = crate::commands::AppMediator::new(AppContext::new(
            crate::paths::AppPaths::for_home(home.path().into()),
            serde_json::Value::Null,
        ));
        let mut older = entry();
        older.work_date = "2026-09-01".into();
        let mut newer = entry();
        newer.work_date = "2026-09-03".into();
        mediator
            .send(CreateTimeEntry { entry: older })
            .await
            .expect("older entry is created");
        mediator
            .send(CreateTimeEntry { entry: newer })
            .await
            .expect("newer entry is created");

        let entries = mediator
            .send(ListTimeEntries {
                from: None,
                to: None,
                include_deleted: true,
            })
            .await
            .expect("entries are listed");
        let dates: Vec<_> = entries
            .iter()
            .map(|entry| entry.work_date.as_str())
            .collect();
        assert_eq!(dates, ["2026-09-03", "2026-09-01"]);
    }

    #[tokio::test]
    async fn restore_command_undeletes_a_synced_entry() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = crate::paths::AppPaths::for_home(home.path().into());
        let mediator = crate::commands::AppMediator::new(AppContext::new(
            paths.clone(),
            serde_json::Value::Null,
        ));

        let repository =
            crate::adapters::outbound::sqlite::SqliteTimeEntryRepository::new(paths.clone());
        let remote = ProviderRemoteId::new("default", ProviderId::new("dataverse"), "remote-1");
        let id = repository
            .import(&entry(), &remote)
            .expect("entry is imported");
        repository.mark_deleted(id).expect("entry is deleted");

        mediator
            .send(RestoreTimeEntry { id: 1 })
            .await
            .expect("entry is restored");

        let restored = mediator
            .send(GetTimeEntry { id: 1 })
            .await
            .expect("entry is loaded");
        assert_eq!(restored.status, "synced");
        assert_eq!(restored.remote_id.as_deref(), Some("remote-1"));
        assert_eq!(restored.remote_ids, vec![remote]);

        assert!(mediator.send(RestoreTimeEntry { id: 1 }).await.is_err());
    }
}
