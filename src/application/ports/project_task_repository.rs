//! Persistence seam for local projects and tasks.

use crate::domain::{project::Project, task::Task};

pub trait ProjectTaskRepository: Send + Sync {
    fn create_project(&self, name: &str, dataverse_id: Option<&str>) -> Result<Project, String>;
    fn list_projects(&self) -> Result<Vec<Project>, String>;
    fn get_project(&self, id: i64) -> Result<Option<Project>, String>;
    fn update_project(&self, project: &Project) -> Result<(), String>;
    fn delete_project(&self, id: i64) -> Result<(), String>;

    fn create_task(
        &self,
        project_id: Option<i64>,
        name: &str,
        dataverse_id: Option<&str>,
    ) -> Result<Task, String>;
    fn list_tasks(&self, project_id: Option<i64>) -> Result<Vec<Task>, String>;
    fn get_task(&self, id: i64) -> Result<Option<Task>, String>;
    fn update_task(&self, task: &Task) -> Result<(), String>;
    fn delete_task(&self, id: i64) -> Result<(), String>;
}
