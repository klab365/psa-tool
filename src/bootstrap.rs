//! Application composition root: select and wire outbound adapters.

use crate::{
    adapters::outbound::{
        dataverse::DataverseProvider, local::LocalProvider, sqlite::SqliteTimeEntryRepository,
    },
    application::{
        ports::{
            project_task_lookup::ProjectTaskLookup, project_task_repository::ProjectTaskRepository,
            provider_administration::ProviderAdministration, provider_discovery::ProviderDiscovery,
            spaces::SpaceRepository, sync_state::SyncStateRepository,
            time_entries::TimeEntryRepository, time_entry_provider::TimeEntryProvider,
        },
        provider::Provider,
    },
    commands::{AppContext, AppDependencies},
    paths::AppPaths,
};
use serde_json::Value;
use std::sync::Arc;

/// Builds application dependencies from validated configuration.
pub fn build_context(paths: AppPaths, config: Value) -> Result<AppContext, String> {
    let active_space = config
        .get("activeSpace")
        .and_then(Value::as_str)
        .unwrap_or("default")
        .to_owned();
    if active_space.is_empty()
        || !active_space
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err("Invalid activeSpace ID; use lowercase letters, digits, and hyphens.".into());
    }
    let selected = crate::config::provider_for_space(&config, &active_space)
        .parse::<Provider>()
        .map_err(|error| error.to_string())?;

    let provider: Arc<dyn TimeEntryProvider> = match selected {
        Provider::Local => Arc::new(LocalProvider),
        Provider::Dataverse => Arc::new(DataverseProvider),
    };
    let project_lookup: Arc<dyn ProjectTaskLookup> = match selected {
        Provider::Local => Arc::new(LocalProvider),
        Provider::Dataverse => Arc::new(DataverseProvider),
    };
    let provider_admin: Arc<dyn ProviderAdministration> = match selected {
        Provider::Local => Arc::new(LocalProvider),
        Provider::Dataverse => Arc::new(DataverseProvider),
    };
    let provider_discovery: Option<Arc<dyn ProviderDiscovery>> = match selected {
        Provider::Local => None,
        Provider::Dataverse => Some(Arc::new(DataverseProvider)),
    };
    let scoped_paths = paths.for_space(&active_space);
    let config = crate::config::for_space(&config, &active_space);
    let spaces_repository = Arc::new(SqliteTimeEntryRepository::new(paths.clone()));
    if !spaces_repository.exists(&active_space)? {
        return Err(format!(
            "Space '{active_space}' does not exist. Use 'worklog space create' first."
        ));
    }
    let spaces: Arc<dyn SpaceRepository> = spaces_repository;
    let repository = Arc::new(SqliteTimeEntryRepository::for_space(
        paths.clone(),
        active_space.clone(),
    ));
    let time_entries: Arc<dyn TimeEntryRepository> = repository.clone();
    let project_tasks: Arc<dyn ProjectTaskRepository> = repository.clone();
    let sync_state: Arc<dyn SyncStateRepository> = repository;
    Ok(AppContext::with_dependencies(
        scoped_paths,
        config,
        AppDependencies {
            time_entries,
            sync_state,
            provider,
            project_lookup,
            project_tasks,
            provider_admin,
            provider_discovery,
            spaces,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_provider_without_a_registered_adapter() {
        let paths = AppPaths::for_home(std::env::temp_dir());
        let result = build_context(paths, json!({"defaultProvider": "other"}));
        assert!(result.is_err_and(|error| error.contains("unsupported provider 'other'")));
    }
}
