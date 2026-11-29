//! Provider-neutral project and task lookup results.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupItem {
    pub id: String,
    pub name: String,
}

impl std::fmt::Display for LookupItem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.name)
    }
}
