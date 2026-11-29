//! Optional metadata-discovery capability implemented by external providers.

use crate::paths::AppPaths;
use serde_json::Value;
use std::{future::Future, pin::Pin};

pub type DiscoveryFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryRequest {
    Entity {
        logical_name: String,
    },
    Find {
        text: String,
    },
    MyResource,
    BindName {
        entity_logical_name: String,
        attribute_logical_name: String,
    },
}

pub trait ProviderDiscovery: Send + Sync {
    fn discover<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
        request: DiscoveryRequest,
    ) -> DiscoveryFuture<'a, String>;
}
