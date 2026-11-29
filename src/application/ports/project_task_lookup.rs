//! Optional provider capability for project and task lookup.

use crate::{domain::project_task::LookupItem, paths::AppPaths};
use serde_json::Value;
use std::{future::Future, pin::Pin};

pub type LookupFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

pub trait ProjectTaskLookup: Send + Sync {
    fn projects<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
        query: &'a str,
    ) -> LookupFuture<'a, Vec<LookupItem>>;

    fn tasks<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
        project_id: Option<&'a str>,
        query: &'a str,
    ) -> LookupFuture<'a, Vec<LookupItem>>;

    fn my_projects<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
    ) -> LookupFuture<'a, Vec<LookupItem>>;
}
