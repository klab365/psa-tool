//! Provider-specific account and connection operations separate from time sync.

use crate::{application::ports::time_entry_provider::ProviderFuture, paths::AppPaths};
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct LoginRequest {
    pub device_code: bool,
    pub browser: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LoginResult {
    pub organization_label: String,
    pub organization_id: Option<String>,
    pub user_id: String,
}

#[derive(Debug, Clone)]
pub struct ProviderCheck {
    pub ok: bool,
    pub label: String,
    pub hint: String,
}

/// Administrative capabilities implemented by an external provider adapter.
pub trait ProviderAdministration: Send + Sync {
    fn login<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
        request: LoginRequest,
    ) -> ProviderFuture<'a, LoginResult>;

    fn logout(&self, paths: &AppPaths) -> Result<(), String>;

    fn is_authenticated(&self, paths: &AppPaths) -> bool;

    fn configuration_checks(&self, config: &Value) -> Vec<ProviderCheck>;

    fn can_check_connection(&self, config: &Value) -> bool;

    fn check_connection<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
    ) -> ProviderFuture<'a, String>;
}
