//! Persistence seam for provider synchronization state.

use crate::{domain::remote_id::ProviderRemoteId, model::TimeEntry};

/// Reads pending work and persists the outcome of remote synchronization.
pub trait SyncStateRepository: Send + Sync {
    fn pending(&self) -> Result<Vec<TimeEntry>, String>;
    fn by_remote_id(&self, remote_id: &ProviderRemoteId) -> Result<Option<TimeEntry>, String>;
    fn import(&self, entry: &TimeEntry, remote_id: &ProviderRemoteId) -> Result<i64, String>;
    fn update_from_provider(&self, id: i64, entry: &TimeEntry) -> Result<(), String>;
    fn delete(&self, id: i64) -> Result<(), String>;
    fn mark_synced(&self, id: i64, remote_id: &ProviderRemoteId) -> Result<(), String>;
    fn record_error(&self, id: i64, message: &str) -> Result<(), String>;
}
