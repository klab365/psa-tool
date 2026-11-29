//! Pulling time entries from Dataverse into the local database.

use crate::{
    application::ports::time_entry_provider::ProviderTimeEntry, commands::AppContext, dates,
};
use medi_rs::{MediCommand, medi_handler, medi_module};
use std::collections::HashSet;

/// Aggregate result of a pull run.
#[derive(Debug, Clone)]
pub struct PullSummary {
    pub from: String,
    pub to: String,
    pub created: usize,
    pub updated: usize,
}

#[derive(MediCommand)]
#[medi_command(return_type = PullSummary, error_type = String)]
pub struct PullTimeEntries {
    pub from: Option<String>,
    pub to: Option<String>,
    pub date: Option<String>,
}

#[medi_handler]
async fn pull_time_entries(
    context: AppContext,
    command: PullTimeEntries,
) -> Result<PullSummary, String> {
    let (from, to) = if command.from.is_none() && command.to.is_none() {
        dates::week(command.date.as_deref())?
    } else {
        (
            command.from.unwrap_or_default(),
            command.to.unwrap_or_default(),
        )
    };
    let provider_id = context.provider.provider_id();
    let remote_entries = context
        .provider
        .pull(&from, &to, &context.paths, &context.config)
        .await?;
    if remote_entries
        .iter()
        .any(|entry| entry.remote_id.provider != provider_id)
    {
        return Err("Provider returned a remote ID for a different provider".into());
    }
    let remote_ids: HashSet<_> = remote_entries
        .iter()
        .map(|record| record.remote_id.clone())
        .collect();

    let mut created = 0;
    let mut updated = 0;
    for ProviderTimeEntry {
        remote_id,
        mut entry,
    } in remote_entries
    {
        super::time_entries::resolve_local_references(&context, &mut entry, true)?;
        match context.sync_state.by_remote_id(&remote_id)? {
            None => {
                context.sync_state.import(&entry, &remote_id)?;
                created += 1
            }
            Some(local) if local.status == "synced" => {
                context.sync_state.update_from_provider(local.id, &entry)?;
                updated += 1
            }
            Some(local) => eprintln!(
                "⚠ Konflikt bei Eintrag #{}: lokaler Status '{}'",
                local.id, local.status
            ),
        }
    }

    // A remote record missing from this range was deleted in Dataverse. Keep
    // unsynchronised local work intact, exactly as the Python implementation.
    for local in context.time_entries.list(Some(&from), Some(&to), false)? {
        if local.status == "synced"
            && local
                .remote_ids
                .iter()
                .find(|remote| remote.provider == provider_id)
                .is_some_and(|remote| !remote_ids.contains(remote))
        {
            context.sync_state.delete(local.id)?;
        }
    }

    Ok(PullSummary {
        from,
        to,
        created,
        updated,
    })
}

medi_module! {
    manifest pull_commands;
    commands {
        crate::commands::pull::PullTimeEntries => crate::commands::pull::pull_time_entries;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        adapters::outbound::sqlite::SqliteTimeEntryRepository,
        application::ports::{
            project_task_repository::ProjectTaskRepository,
            time_entries::TimeEntryRepository,
            time_entry_provider::{ProviderFuture, TimeEntryProvider},
        },
        commands::AppMediator,
        domain::remote_id::{ProviderId, ProviderRemoteId},
        model::TimeEntry,
        paths::AppPaths,
    };
    use serde_json::Value;
    use std::sync::Arc;

    struct PullProvider;

    impl TimeEntryProvider for PullProvider {
        fn provider_id(&self) -> ProviderId {
            ProviderId::new("test")
        }

        fn push<'a>(
            &'a self,
            _operation: crate::application::ports::time_entry_provider::PushOperation,
            _paths: &'a AppPaths,
            _config: &'a Value,
        ) -> ProviderFuture<'a, Option<ProviderRemoteId>> {
            Box::pin(async { Ok(None) })
        }

        fn pull<'a>(
            &'a self,
            _from: &'a str,
            _to: &'a str,
            _paths: &'a AppPaths,
            _config: &'a Value,
        ) -> ProviderFuture<'a, Vec<ProviderTimeEntry>> {
            Box::pin(async {
                let entry = TimeEntry {
                    id: 0,
                    space_id: "default".into(),
                    work_date: "2026-09-01".into(),
                    project_id: Some("dataverse-project".into()),
                    project_name: Some("Imported project".into()),
                    local_project_id: None,
                    task_id: Some("dataverse-task".into()),
                    task_name: Some("Imported task".into()),
                    local_task_id: None,
                    hours: 1.0,
                    description: None,
                    remote_id: Some("remote-entry".into()),
                    remote_ids: Vec::new(),
                    status: "synced".into(),
                    entry_status: None,
                    error: None,
                };
                Ok(vec![ProviderTimeEntry {
                    remote_id: ProviderRemoteId::new(
                        "default",
                        ProviderId::new("test"),
                        "remote-entry",
                    ),
                    entry,
                }])
            })
        }
    }

    #[tokio::test]
    async fn pulled_projects_and_tasks_are_saved_as_local_entities() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().into());
        let repository = Arc::new(SqliteTimeEntryRepository::new(paths.clone()));
        let mediator = AppMediator::new(crate::commands::AppContext::with_repositories(
            paths,
            serde_json::json!({}),
            repository.clone(),
            repository.clone(),
            Arc::new(PullProvider),
        ));

        let summary = mediator
            .send(PullTimeEntries {
                from: Some("2026-09-01".into()),
                to: Some("2026-09-01".into()),
                date: None,
            })
            .await
            .expect("pull succeeds");
        let entry = repository
            .list(Some("2026-09-01"), Some("2026-09-01"), false)
            .expect("entries can be read")
            .remove(0);
        let projects = repository.list_projects().expect("projects can be read");
        let tasks = repository
            .list_tasks(entry.local_project_id)
            .expect("tasks can be read");

        assert_eq!(summary.created, 1);
        assert_eq!(entry.local_project_id, Some(projects[0].id));
        assert_eq!(projects[0].name, "Imported project");
        assert_eq!(
            projects[0].dataverse_id.as_deref(),
            Some("dataverse-project")
        );
        assert_eq!(entry.local_task_id, Some(tasks[0].id));
        assert_eq!(tasks[0].name, "Imported task");
        assert_eq!(tasks[0].dataverse_id.as_deref(), Some("dataverse-task"));
    }
}
