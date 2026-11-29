//! Persistence seam for local time-entry use cases.

use crate::model::TimeEntry;

/// Stores and retrieves local time entries without exposing SQLite details.
pub trait TimeEntryRepository: Send + Sync {
    fn create(&self, entry: &TimeEntry) -> Result<i64, String>;
    fn mark_deleted(&self, id: i64) -> Result<bool, String>;
    fn restore(&self, id: i64) -> Result<bool, String>;
    fn list(
        &self,
        from: Option<&str>,
        to: Option<&str>,
        include_deleted: bool,
    ) -> Result<Vec<TimeEntry>, String>;
    fn get(&self, id: i64) -> Result<Option<TimeEntry>, String>;
    fn update(&self, id: i64, entry: &TimeEntry) -> Result<(), String>;
}
