//! External-provider capabilities used by sync and pull use cases.

use crate::{
    domain::remote_id::{ProviderId, ProviderRemoteId},
    model::TimeEntry,
    paths::AppPaths,
};
use serde_json::Value;
use std::{future::Future, pin::Pin};

pub type ProviderFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

#[derive(Debug, Clone)]
pub enum PushOperation {
    Create(TimeEntry),
    Update {
        remote_id: ProviderRemoteId,
        entry: TimeEntry,
    },
    Delete {
        remote_id: ProviderRemoteId,
    },
}

#[derive(Debug, Clone)]
pub struct ProviderTimeEntry {
    pub remote_id: ProviderRemoteId,
    pub entry: TimeEntry,
}

/// Provider operations required by local push-sync and remote pull.
pub trait TimeEntryProvider: Send + Sync {
    fn provider_id(&self) -> ProviderId;

    fn push<'a>(
        &'a self,
        operation: PushOperation,
        paths: &'a AppPaths,
        config: &'a Value,
    ) -> ProviderFuture<'a, Option<ProviderRemoteId>>;

    fn pull<'a>(
        &'a self,
        from: &'a str,
        to: &'a str,
        paths: &'a AppPaths,
        config: &'a Value,
    ) -> ProviderFuture<'a, Vec<ProviderTimeEntry>>;
}
