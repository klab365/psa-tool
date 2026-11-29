//! Application use cases grouped by feature.
//!
//! Each child module owns its command types and `medi-rs` handlers. The CLI
//! adapts parsed arguments to these commands and does not access persistence
//! directly.

use crate::{
    application::ports::{
        project_task_lookup::ProjectTaskLookup, project_task_repository::ProjectTaskRepository,
        provider_administration::ProviderAdministration, provider_discovery::ProviderDiscovery,
        spaces::SpaceRepository, sync_state::SyncStateRepository,
        time_entries::TimeEntryRepository, time_entry_provider::TimeEntryProvider,
    },
    paths::AppPaths,
};
use medi_rs::{medi_module, mediator};
use serde_json::Value;
use std::sync::Arc;

pub mod auth;
pub mod config;
pub mod discover;
pub mod doctor;
pub mod projects;
pub mod pull;
pub mod spaces;
pub mod sync;
pub mod time_entries;

use auth::auth_commands as auth_manifest;
use config::config_commands as config_manifest;
use discover::discover_commands as discover_manifest;
use doctor::doctor_commands as doctor_manifest;
use projects::projects_commands as projects_manifest;
use pull::pull_commands as pull_manifest;
use spaces::spaces_commands as spaces_manifest;
use sync::sync_commands as sync_manifest;
use time_entries::time_entries as time_entries_manifest;

/// Adapter ports composed for one CLI invocation.
pub struct AppDependencies {
    pub time_entries: Arc<dyn TimeEntryRepository>,
    pub sync_state: Arc<dyn SyncStateRepository>,
    pub provider: Arc<dyn TimeEntryProvider>,
    pub project_lookup: Arc<dyn ProjectTaskLookup>,
    pub project_tasks: Arc<dyn ProjectTaskRepository>,
    pub provider_admin: Arc<dyn ProviderAdministration>,
    pub provider_discovery: Option<Arc<dyn ProviderDiscovery>>,
    pub spaces: Arc<dyn SpaceRepository>,
}

/// Dependencies shared by all command handlers for one CLI invocation.
#[derive(Clone)]
pub struct AppContext {
    pub paths: AppPaths,
    pub config: Value,
    pub time_entries: Arc<dyn TimeEntryRepository>,
    pub sync_state: Arc<dyn SyncStateRepository>,
    pub provider: Arc<dyn TimeEntryProvider>,
    pub project_lookup: Arc<dyn ProjectTaskLookup>,
    pub project_tasks: Arc<dyn ProjectTaskRepository>,
    pub provider_admin: Arc<dyn ProviderAdministration>,
    pub provider_discovery: Option<Arc<dyn ProviderDiscovery>>,
    pub spaces: Arc<dyn SpaceRepository>,
    pub active_space: String,
}

impl AppContext {
    #[cfg(test)]
    pub fn new(paths: AppPaths, config: Value) -> Self {
        let repository = Arc::new(
            crate::adapters::outbound::sqlite::SqliteTimeEntryRepository::new(paths.clone()),
        );
        Self {
            paths: paths.clone(),
            config,
            time_entries: repository.clone(),
            sync_state: repository.clone(),
            provider: Arc::new(crate::adapters::outbound::dataverse::DataverseProvider),
            project_lookup: Arc::new(crate::adapters::outbound::dataverse::DataverseProvider),
            project_tasks: repository.clone(),
            provider_admin: Arc::new(crate::adapters::outbound::dataverse::DataverseProvider),
            provider_discovery: Some(Arc::new(
                crate::adapters::outbound::dataverse::DataverseProvider,
            )),
            spaces: repository,
            active_space: "default".into(),
        }
    }

    #[cfg(test)]
    pub fn with_time_entry_repository(
        paths: AppPaths,
        config: Value,
        time_entries: Arc<dyn TimeEntryRepository>,
    ) -> Self {
        let sync_state = Arc::new(
            crate::adapters::outbound::sqlite::SqliteTimeEntryRepository::new(paths.clone()),
        );
        Self {
            paths: paths.clone(),
            config,
            time_entries,
            sync_state,
            provider: Arc::new(crate::adapters::outbound::dataverse::DataverseProvider),
            project_lookup: Arc::new(crate::adapters::outbound::dataverse::DataverseProvider),
            project_tasks: Arc::new(
                crate::adapters::outbound::sqlite::SqliteTimeEntryRepository::new(paths.clone()),
            ),
            provider_admin: Arc::new(crate::adapters::outbound::dataverse::DataverseProvider),
            provider_discovery: Some(Arc::new(
                crate::adapters::outbound::dataverse::DataverseProvider,
            )),
            spaces: Arc::new(
                crate::adapters::outbound::sqlite::SqliteTimeEntryRepository::new(paths.clone()),
            ),
            active_space: "default".into(),
        }
    }

    #[cfg(test)]
    pub fn with_repositories(
        paths: AppPaths,
        config: Value,
        time_entries: Arc<dyn TimeEntryRepository>,
        sync_state: Arc<dyn SyncStateRepository>,
        provider: Arc<dyn TimeEntryProvider>,
    ) -> Self {
        Self::with_dependencies(
            paths.clone(),
            config,
            AppDependencies {
                time_entries,
                sync_state,
                provider,
                project_lookup: Arc::new(crate::adapters::outbound::dataverse::DataverseProvider),
                project_tasks: Arc::new(
                    crate::adapters::outbound::sqlite::SqliteTimeEntryRepository::new(
                        paths.clone(),
                    ),
                ),
                provider_admin: Arc::new(crate::adapters::outbound::dataverse::DataverseProvider),
                provider_discovery: Some(Arc::new(
                    crate::adapters::outbound::dataverse::DataverseProvider,
                )),
                spaces: Arc::new(
                    crate::adapters::outbound::sqlite::SqliteTimeEntryRepository::new(
                        paths.clone(),
                    ),
                ),
            },
        )
    }

    pub fn with_dependencies(
        paths: AppPaths,
        config: Value,
        dependencies: AppDependencies,
    ) -> Self {
        let active_space = config
            .get("activeSpace")
            .and_then(Value::as_str)
            .unwrap_or("default")
            .to_owned();
        Self {
            paths: paths.clone(),
            config,
            time_entries: dependencies.time_entries,
            sync_state: dependencies.sync_state,
            provider: dependencies.provider,
            project_lookup: dependencies.project_lookup,
            project_tasks: dependencies.project_tasks,
            provider_admin: dependencies.provider_admin,
            provider_discovery: dependencies.provider_discovery,
            spaces: dependencies.spaces,
            active_space,
        }
    }
}

medi_module! {
    manifest application_context;
    resources { AppContext; }
}

mediator! {
    pub struct AppMediator {
        event_queue_capacity: 1;
        event_workers: 1;
        modules: [
            application_context,
            auth_manifest,
            config_manifest,
            discover_manifest,
            doctor_manifest,
            pull_manifest,
            projects_manifest,
            sync_manifest,
            spaces_manifest,
            time_entries_manifest
        ];
    }
}
