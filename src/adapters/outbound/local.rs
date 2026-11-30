//! Local-only provider implementation: no remote synchronization or account.

use crate::{
    application::ports::{
        project_task_lookup::{LookupFuture, ProjectTaskLookup},
        provider_administration::{
            LoginRequest, LoginResult, ProviderAdministration, ProviderCheck,
        },
        time_entry_provider::{
            ProviderFuture, ProviderTimeEntry, PushOperation, TimeEntryProvider,
        },
    },
    domain::remote_id::ProviderId,
    paths::AppPaths,
};
use serde_json::Value;

pub struct LocalProvider;

impl TimeEntryProvider for LocalProvider {
    fn provider_id(&self) -> ProviderId {
        ProviderId::new("local")
    }

    fn push<'a>(
        &'a self,
        _operation: PushOperation,
        _paths: &'a AppPaths,
        _config: &'a Value,
    ) -> ProviderFuture<'a, Option<crate::domain::remote_id::ProviderRemoteId>> {
        Box::pin(async { Err("Der lokale Provider unterstützt keinen Remote-Sync.".into()) })
    }

    fn pull<'a>(
        &'a self,
        _from: &'a str,
        _to: &'a str,
        _paths: &'a AppPaths,
        _config: &'a Value,
    ) -> ProviderFuture<'a, Vec<ProviderTimeEntry>> {
        Box::pin(async { Err("Der lokale Provider unterstützt keinen Remote-Import.".into()) })
    }
}

impl ProjectTaskLookup for LocalProvider {
    fn projects<'a>(
        &'a self,
        _paths: &'a AppPaths,
        _config: &'a Value,
        _query: &'a str,
    ) -> LookupFuture<'a, Vec<crate::domain::project_task::LookupItem>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn tasks<'a>(
        &'a self,
        _paths: &'a AppPaths,
        _config: &'a Value,
        _project_id: Option<&'a str>,
        _query: &'a str,
    ) -> LookupFuture<'a, Vec<crate::domain::project_task::LookupItem>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn my_projects<'a>(
        &'a self,
        _paths: &'a AppPaths,
        _config: &'a Value,
    ) -> LookupFuture<'a, Vec<crate::domain::project_task::LookupItem>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

impl ProviderAdministration for LocalProvider {
    fn login<'a>(
        &'a self,
        _paths: &'a AppPaths,
        _config: &'a Value,
        _request: LoginRequest,
    ) -> ProviderFuture<'a, LoginResult> {
        Box::pin(async { Err("Der lokale Provider benötigt keine Anmeldung.".into()) })
    }

    fn logout(&self, _paths: &AppPaths) -> Result<(), String> {
        Ok(())
    }

    fn is_authenticated(&self, _paths: &AppPaths) -> bool {
        false
    }

    fn configuration_checks(&self, _config: &Value) -> Vec<ProviderCheck> {
        Vec::new()
    }

    fn can_check_connection(&self, _config: &Value) -> bool {
        false
    }

    fn check_connection<'a>(
        &'a self,
        _paths: &'a AppPaths,
        _config: &'a Value,
    ) -> ProviderFuture<'a, String> {
        Box::pin(async { Err("Der lokale Provider hat keine Remote-Verbindung.".into()) })
    }
}
