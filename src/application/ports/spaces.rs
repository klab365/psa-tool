//! Persistence seam for workspace management.

use crate::domain::space::Space;

pub trait SpaceRepository: Send + Sync {
    fn create(&self, id: &str, name: &str) -> Result<(), String>;
    fn list(&self) -> Result<Vec<Space>, String>;
    fn exists(&self, id: &str) -> Result<bool, String>;
}
