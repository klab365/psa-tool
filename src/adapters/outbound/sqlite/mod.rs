//! SQLite implementation of local entry and synchronization repositories.

mod database;

use crate::{
    application::ports::{
        project_task_repository::ProjectTaskRepository, spaces::SpaceRepository,
        sync_state::SyncStateRepository, time_entries::TimeEntryRepository,
    },
    domain::{project::Project, remote_id::ProviderRemoteId, task::Task},
    model::TimeEntry,
    paths::AppPaths,
};

/// Opens the existing SQLite store for each repository operation.
#[derive(Clone)]
pub struct SqliteTimeEntryRepository {
    paths: AppPaths,
    space_id: String,
}

impl SqliteTimeEntryRepository {
    pub fn new(paths: AppPaths) -> Self {
        Self::for_space(paths, "default")
    }

    pub fn for_space(paths: AppPaths, space_id: impl Into<String>) -> Self {
        Self {
            paths,
            space_id: space_id.into(),
        }
    }

    fn open(&self) -> Result<rusqlite::Connection, String> {
        database::open(&self.paths).map_err(|error| error.to_string())
    }

    fn validate_remote_space(&self, remote_id: &ProviderRemoteId) -> Result<(), String> {
        if remote_id.space_id != self.space_id {
            return Err(format!(
                "Remote ID belongs to space '{}', not '{}'.",
                remote_id.space_id, self.space_id
            ));
        }
        Ok(())
    }
}

impl SpaceRepository for SqliteTimeEntryRepository {
    fn create(&self, id: &str, name: &str) -> Result<(), String> {
        let connection = self.open()?;
        database::create_space(&connection, id, name).map_err(|error| error.to_string())
    }

    fn list(&self) -> Result<Vec<crate::domain::space::Space>, String> {
        let connection = self.open()?;
        database::list_spaces(&connection).map_err(|error| error.to_string())
    }

    fn exists(&self, id: &str) -> Result<bool, String> {
        let connection = self.open()?;
        database::space_exists(&connection, id).map_err(|error| error.to_string())
    }
}

impl ProjectTaskRepository for SqliteTimeEntryRepository {
    fn create_project(&self, name: &str, dataverse_id: Option<&str>) -> Result<Project, String> {
        let connection = self.open()?;
        database::create_project(&connection, &self.space_id, name, dataverse_id)
            .map_err(|error| error.to_string())
    }

    fn list_projects(&self) -> Result<Vec<Project>, String> {
        let connection = self.open()?;
        database::list_projects(&connection, &self.space_id).map_err(|error| error.to_string())
    }

    fn get_project(&self, id: i64) -> Result<Option<Project>, String> {
        let connection = self.open()?;
        database::get_project(&connection, &self.space_id, id).map_err(|error| error.to_string())
    }

    fn update_project(&self, project: &Project) -> Result<(), String> {
        if project.space_id != self.space_id {
            return Err("Project belongs to a different space".into());
        }
        let connection = self.open()?;
        database::update_project(&connection, project).map_err(|error| error.to_string())
    }

    fn delete_project(&self, id: i64) -> Result<(), String> {
        let connection = self.open()?;
        database::delete_project(&connection, &self.space_id, id).map_err(|error| error.to_string())
    }

    fn create_task(
        &self,
        project_id: Option<i64>,
        name: &str,
        dataverse_id: Option<&str>,
    ) -> Result<Task, String> {
        let connection = self.open()?;
        database::create_task(&connection, &self.space_id, project_id, name, dataverse_id)
            .map_err(|error| error.to_string())
    }

    fn list_tasks(&self, project_id: Option<i64>) -> Result<Vec<Task>, String> {
        let connection = self.open()?;
        database::list_tasks(&connection, &self.space_id, project_id)
            .map_err(|error| error.to_string())
    }

    fn get_task(&self, id: i64) -> Result<Option<Task>, String> {
        let connection = self.open()?;
        database::get_task(&connection, &self.space_id, id).map_err(|error| error.to_string())
    }

    fn update_task(&self, task: &Task) -> Result<(), String> {
        if task.space_id != self.space_id {
            return Err("Task belongs to a different space".into());
        }
        let connection = self.open()?;
        database::update_task(&connection, task).map_err(|error| error.to_string())
    }

    fn delete_task(&self, id: i64) -> Result<(), String> {
        let connection = self.open()?;
        database::delete_task(&connection, &self.space_id, id).map_err(|error| error.to_string())
    }
}

impl TimeEntryRepository for SqliteTimeEntryRepository {
    fn create(&self, entry: &TimeEntry) -> Result<i64, String> {
        let mut connection = self.open()?;
        database::insert(&mut connection, &self.space_id, entry, None, "new")
            .map_err(|error| error.to_string())
    }

    fn mark_deleted(&self, id: i64) -> Result<bool, String> {
        let connection = self.open()?;
        database::mark_deleted(&connection, &self.space_id, id).map_err(|error| error.to_string())
    }

    fn restore(&self, id: i64) -> Result<bool, String> {
        let connection = self.open()?;
        database::restore(&connection, &self.space_id, id).map_err(|error| error.to_string())
    }

    fn list(
        &self,
        from: Option<&str>,
        to: Option<&str>,
        include_deleted: bool,
    ) -> Result<Vec<TimeEntry>, String> {
        let connection = self.open()?;
        database::list(&connection, &self.space_id, from, to, include_deleted)
            .map_err(|error| error.to_string())
    }

    fn get(&self, id: i64) -> Result<Option<TimeEntry>, String> {
        let connection = self.open()?;
        database::get(&connection, &self.space_id, id).map_err(|error| error.to_string())
    }

    fn update(&self, id: i64, entry: &TimeEntry) -> Result<(), String> {
        let connection = self.open()?;
        database::update_local(&connection, &self.space_id, id, entry)
            .map_err(|error| error.to_string())
    }
}

impl SyncStateRepository for SqliteTimeEntryRepository {
    fn pending(&self) -> Result<Vec<TimeEntry>, String> {
        let connection = self.open()?;
        database::pending(&connection, &self.space_id).map_err(|error| error.to_string())
    }

    fn by_remote_id(&self, remote_id: &ProviderRemoteId) -> Result<Option<TimeEntry>, String> {
        self.validate_remote_space(remote_id)?;
        let connection = self.open()?;
        database::by_remote_id(&connection, remote_id).map_err(|error| error.to_string())
    }

    fn import(&self, entry: &TimeEntry, remote_id: &ProviderRemoteId) -> Result<i64, String> {
        self.validate_remote_space(remote_id)?;
        let mut connection = self.open()?;
        database::insert(
            &mut connection,
            &self.space_id,
            entry,
            Some(remote_id),
            "synced",
        )
        .map_err(|error| error.to_string())
    }

    fn update_from_provider(&self, id: i64, entry: &TimeEntry) -> Result<(), String> {
        let connection = self.open()?;
        database::update_synced(&connection, &self.space_id, id, entry)
            .map_err(|error| error.to_string())
    }

    fn delete(&self, id: i64) -> Result<(), String> {
        let connection = self.open()?;
        database::delete(&connection, &self.space_id, id).map_err(|error| error.to_string())
    }

    fn mark_synced(&self, id: i64, remote_id: &ProviderRemoteId) -> Result<(), String> {
        self.validate_remote_space(remote_id)?;
        let mut connection = self.open()?;
        database::synced(&mut connection, &self.space_id, id, remote_id)
            .map_err(|error| error.to_string())
    }

    fn record_error(&self, id: i64, message: &str) -> Result<(), String> {
        let connection = self.open()?;
        database::error(&connection, &self.space_id, id, message).map_err(|error| error.to_string())
    }
}
