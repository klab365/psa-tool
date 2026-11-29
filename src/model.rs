use crate::domain::remote_id::ProviderRemoteId;

#[derive(Debug, Clone)]
pub struct TimeEntry {
    pub id: i64,
    pub space_id: String,
    pub work_date: String,
    /// Dataverse IDs retained for provider sync compatibility.
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub local_project_id: Option<i64>,
    pub task_id: Option<String>,
    pub local_task_id: Option<i64>,
    pub task_name: Option<String>,
    pub hours: f64,
    pub description: Option<String>,
    /// Legacy Dataverse remote ID retained for CLI and database compatibility.
    pub remote_id: Option<String>,
    /// Provider-scoped identities, so separate providers may reuse the same ID.
    pub remote_ids: Vec<ProviderRemoteId>,
    pub status: String,
    pub entry_status: Option<String>,
    pub error: Option<String>,
}

impl TimeEntry {
    pub fn remote_id_for(&self, provider: &crate::domain::remote_id::ProviderId) -> Option<&str> {
        self.remote_ids
            .iter()
            .find(|remote| &remote.provider == provider)
            .map(|remote| remote.value.as_str())
    }
}

impl std::fmt::Display for TimeEntry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "#{} {} | {}h | {} | {}",
            self.id,
            self.work_date,
            self.hours,
            self.project_name.as_deref().unwrap_or("Ohne Projekt"),
            self.description.as_deref().unwrap_or_default()
        )
    }
}
