//! Synchronisation of local time entries with Dataverse.
//!
//! The handler performs the push/patch/delete loop and returns a structured
//! summary so that both the CLI and the web layer can render the outcome.

use crate::{
    application::ports::time_entry_provider::PushOperation,
    commands::AppContext,
    domain::remote_id::{ProviderId, ProviderRemoteId},
};
use medi_rs::{MediCommand, medi_handler, medi_module};

/// Outcome of a single entry during a sync run.
#[derive(Debug, Clone)]
pub struct SyncOutcome {
    pub label: String,
    /// Imperative verb for the dry-run output, e.g. `CREATE`.
    pub action: &'static str,
    pub ok: bool,
    pub error: Option<String>,
}

/// Aggregate result of a sync run.
#[derive(Debug, Clone)]
pub struct SyncSummary {
    pub dry_run: bool,
    pub created: usize,
    pub updated: usize,
    pub deleted: usize,
    pub failed: usize,
    pub outcomes: Vec<SyncOutcome>,
}

impl SyncSummary {
    pub fn is_empty(&self) -> bool {
        self.outcomes.is_empty()
    }

    /// Human-readable one-line summary shown after the run.
    pub fn message(&self) -> String {
        if self.dry_run {
            format!(
                "Dry-run fertig: {} erstellen, {} aktualisieren, {} löschen.",
                self.created, self.updated, self.deleted
            )
        } else if self.failed == 0 {
            format!(
                "Sync fertig: {} erstellt, {} aktualisiert, {} gelöscht.",
                self.created, self.updated, self.deleted
            )
        } else {
            format!(
                "Sync fertig: {} erstellt, {} aktualisiert, {} gelöscht, {} fehlgeschlagen.",
                self.created, self.updated, self.deleted, self.failed
            )
        }
    }
}

fn remote_id_for(
    entry: &crate::model::TimeEntry,
    provider: &ProviderId,
) -> Result<ProviderRemoteId, String> {
    entry
        .remote_ids
        .iter()
        .find(|remote| &remote.provider == provider)
        .cloned()
        .or_else(|| {
            (provider.as_str() == "dataverse")
                .then(|| entry.remote_id.clone())
                .flatten()
                .map(|id| ProviderRemoteId::new(entry.space_id.clone(), provider.clone(), id))
        })
        .ok_or_else(|| {
            format!(
                "Eintrag #{} hat keine Remote-ID für diesen Provider.",
                entry.id
            )
        })
}

#[derive(MediCommand)]
#[medi_command(return_type = SyncSummary, error_type = String)]
pub struct SyncTimeEntries {
    pub dry_run: bool,
}

#[medi_handler]
async fn sync_time_entries(
    context: AppContext,
    command: SyncTimeEntries,
) -> Result<SyncSummary, String> {
    let pending = context.sync_state.pending()?;
    let dry = command.dry_run;

    if pending.is_empty() {
        return Ok(SyncSummary {
            dry_run: dry,
            created: 0,
            updated: 0,
            deleted: 0,
            failed: 0,
            outcomes: Vec::new(),
        });
    }

    let mut created = 0;
    let mut updated = 0;
    let mut deleted = 0;
    let mut failed = 0;
    let mut outcomes = Vec::new();

    for mut entry in pending {
        if entry.status != "deleted"
            && let Err(error) =
                super::time_entries::resolve_local_references(&context, &mut entry, false)
        {
            failed += 1;
            context.sync_state.record_error(entry.id, &error)?;
            outcomes.push(SyncOutcome {
                label: entry.to_string(),
                action: "SYNC",
                ok: false,
                error: Some(error),
            });
            continue;
        }
        let label = format!(
            "{} | {} | {}h",
            entry.work_date,
            entry.project_name.as_deref().unwrap_or("?"),
            entry.hours
        );
        let (kind, action) = match entry.status.as_str() {
            "deleted" => ("deleted", "DELETE"),
            "new" => ("created", "CREATE"),
            _ => ("updated", "UPDATE"),
        };
        // Dry-run remains local: provider code is not called and no token is required.
        let provider_id = context.provider.provider_id();
        let existing_remote_id = if kind == "created" {
            None
        } else {
            match remote_id_for(&entry, &provider_id) {
                Ok(remote_id) => Some(remote_id),
                Err(error) => {
                    failed += 1;
                    context.sync_state.record_error(entry.id, &error)?;
                    outcomes.push(SyncOutcome {
                        label,
                        action,
                        ok: false,
                        error: Some(error),
                    });
                    continue;
                }
            }
        };
        let operation = match kind {
            "deleted" => PushOperation::Delete {
                remote_id: existing_remote_id.clone().expect("remote ID checked above"),
            },
            "created" => PushOperation::Create(entry.clone()),
            _ => PushOperation::Update {
                remote_id: existing_remote_id.clone().expect("remote ID checked above"),
                entry: entry.clone(),
            },
        };
        let result = if dry {
            Ok(())
        } else {
            context
                .provider
                .push(operation, &context.paths, &context.config)
                .await
                .and_then(|returned_remote_id| match kind {
                    "deleted" => context.sync_state.delete(entry.id),
                    "created" => match returned_remote_id {
                        Some(id) if id.provider == provider_id => {
                            context.sync_state.mark_synced(entry.id, &id)
                        }
                        Some(_) => {
                            Err("Provider returned a remote ID for a different provider".into())
                        }
                        None => Err("Provider did not return a remote ID".into()),
                    },
                    _ => context.sync_state.mark_synced(
                        entry.id,
                        existing_remote_id
                            .as_ref()
                            .expect("remote ID checked above"),
                    ),
                })
        };
        match result {
            Ok(()) => {
                match kind {
                    "deleted" => deleted += 1,
                    "created" => created += 1,
                    _ => updated += 1,
                }
                outcomes.push(SyncOutcome {
                    label,
                    action,
                    ok: true,
                    error: None,
                });
            }
            Err(error) => {
                failed += 1;
                context.sync_state.record_error(entry.id, &error)?;
                outcomes.push(SyncOutcome {
                    label,
                    action,
                    ok: false,
                    error: Some(error),
                });
            }
        }
    }

    Ok(SyncSummary {
        dry_run: dry,
        created,
        updated,
        deleted,
        failed,
        outcomes,
    })
}

medi_module! {
    manifest sync_commands;
    commands {
        crate::commands::sync::SyncTimeEntries => crate::commands::sync::sync_time_entries;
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
            time_entry_provider::{ProviderFuture, ProviderTimeEntry, TimeEntryProvider},
        },
        commands::AppMediator,
        model::TimeEntry,
        paths::AppPaths,
    };
    use serde_json::Value;
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    struct CountingProvider {
        calls: AtomicUsize,
        synced_references: Mutex<Option<(Option<String>, Option<String>)>>,
    }

    impl TimeEntryProvider for CountingProvider {
        fn provider_id(&self) -> ProviderId {
            ProviderId::new("test")
        }

        fn push<'a>(
            &'a self,
            operation: PushOperation,
            _paths: &'a AppPaths,
            _config: &'a Value,
        ) -> ProviderFuture<'a, Option<ProviderRemoteId>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let entry = match operation {
                PushOperation::Create(entry) | PushOperation::Update { entry, .. } => Some(entry),
                PushOperation::Delete { .. } => None,
            };
            if let Some(entry) = entry {
                *self.synced_references.lock().expect("reference mutex") =
                    Some((entry.project_id, entry.task_id));
            }
            Box::pin(async {
                Ok(Some(ProviderRemoteId::new(
                    "default",
                    ProviderId::new("test"),
                    "remote-1",
                )))
            })
        }

        fn pull<'a>(
            &'a self,
            _from: &'a str,
            _to: &'a str,
            _paths: &'a AppPaths,
            _config: &'a Value,
        ) -> ProviderFuture<'a, Vec<ProviderTimeEntry>> {
            Box::pin(async { Ok(Vec::new()) })
        }
    }

    #[tokio::test]
    async fn dry_run_does_not_call_the_provider() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().into());
        let repository = Arc::new(SqliteTimeEntryRepository::new(paths.clone()));
        repository
            .create(&TimeEntry {
                id: 0,
                space_id: "default".into(),
                work_date: "2026-09-01".into(),
                project_id: None,
                project_name: Some("Project".into()),
                local_project_id: None,
                task_id: None,
                task_name: None,
                local_task_id: None,
                hours: 1.0,
                description: None,
                remote_id: None,
                remote_ids: Vec::new(),
                status: "new".into(),
                entry_status: None,
                error: None,
            })
            .expect("pending entry is stored");

        let provider = Arc::new(CountingProvider {
            calls: AtomicUsize::new(0),
            synced_references: Mutex::new(None),
        });
        let context = crate::commands::AppContext::with_repositories(
            paths,
            serde_json::json!({}),
            repository.clone(),
            repository.clone(),
            provider.clone(),
        );
        let mediator = AppMediator::new(context);
        let result = mediator
            .send(SyncTimeEntries { dry_run: true })
            .await
            .expect("dry run succeeds without provider access");

        assert!(result.dry_run);
        assert_eq!(result.created, 1);
        assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
        assert!(
            repository
                .list_projects()
                .expect("projects can be read")
                .is_empty()
        );
    }

    #[tokio::test]
    async fn successful_push_persists_the_provider_remote_id() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().into());
        let repository = Arc::new(SqliteTimeEntryRepository::new(paths.clone()));
        let project = repository
            .create_project("Project", None)
            .expect("local project is stored");
        let task = repository
            .create_task(Some(project.id), "Task", None)
            .expect("local task is stored");
        let id = repository
            .create(&TimeEntry {
                id: 0,
                space_id: "default".into(),
                work_date: "2026-09-01".into(),
                project_id: None,
                project_name: None,
                local_project_id: Some(project.id),
                task_id: None,
                task_name: None,
                local_task_id: Some(task.id),
                hours: 1.0,
                description: None,
                remote_id: None,
                remote_ids: Vec::new(),
                status: "new".into(),
                entry_status: None,
                error: None,
            })
            .expect("pending entry is stored");

        let provider = Arc::new(CountingProvider {
            calls: AtomicUsize::new(0),
            synced_references: Mutex::new(None),
        });
        let context = crate::commands::AppContext::with_repositories(
            paths,
            serde_json::json!({}),
            repository.clone(),
            repository.clone(),
            provider.clone(),
        );
        let mediator = AppMediator::new(context);
        let result = mediator
            .send(SyncTimeEntries { dry_run: false })
            .await
            .expect("provider push succeeds");
        let mut project = repository
            .get_project(project.id)
            .expect("project can be read")
            .expect("project remains stored");
        project.dataverse_id = Some("dataverse-project".into());
        repository
            .update_project(&project)
            .expect("project link is updated");
        let mut task = repository
            .get_task(task.id)
            .expect("task can be read")
            .expect("task remains stored");
        task.dataverse_id = Some("dataverse-task".into());
        repository.update_task(&task).expect("task link is updated");
        let update_result = mediator
            .send(SyncTimeEntries { dry_run: false })
            .await
            .expect("updated local links are synced");
        let stored = repository
            .get(id)
            .expect("entry can be read")
            .expect("entry remains stored");

        assert_eq!(result.created, 1);
        assert_eq!(update_result.updated, 1);
        assert_eq!(provider.calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            *provider.synced_references.lock().expect("reference mutex"),
            Some((
                Some("dataverse-project".into()),
                Some("dataverse-task".into())
            ))
        );
        assert_eq!(
            stored.remote_id_for(&ProviderId::new("test")),
            Some("remote-1")
        );
        assert_eq!(stored.status, "synced");
    }
}
