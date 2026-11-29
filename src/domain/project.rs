//! A project owned by one local Space, optionally linked to Dataverse.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: i64,
    pub space_id: String,
    pub name: String,
    pub dataverse_id: Option<String>,
}
