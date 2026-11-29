//! A task owned by one local Space and optionally associated with a project.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: i64,
    pub space_id: String,
    pub project_id: Option<i64>,
    pub name: String,
    pub dataverse_id: Option<String>,
}
