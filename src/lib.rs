//! Rust implementation of Worklog.
//!
//! Modules are introduced incrementally while retaining compatibility with the
//! existing application's files in `~/.psa-tool`, which are migrated on startup.

// The `default_config` JSON literal grows with each mapping option and exceeds
// the default macro recursion limit; raise it so `serde_json::json!` expands.
#![recursion_limit = "256"]

pub mod adapters;
pub mod application;
pub mod bootstrap;
pub mod commands;
pub mod config;
pub mod dates;
pub mod domain;
pub mod interactive;
pub mod model;
pub mod paths;
