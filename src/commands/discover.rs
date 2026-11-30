//! Provider metadata and project discovery use cases.

use crate::{
    application::ports::provider_discovery::{DiscoveryRequest, ProviderDiscovery},
    commands::AppContext,
};
use medi_rs::{MediCommand, medi_handler, medi_module};
use std::sync::Arc;

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct DiscoverMyProjects;

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct DiscoverEntity {
    pub logical_name: String,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct DiscoverFind {
    pub text: String,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct DiscoverMyresource;

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct DiscoverBindname {
    pub entity_logical_name: String,
    pub attribute_logical_name: String,
}

async fn discover_with_provider(
    discovery: Option<&Arc<dyn ProviderDiscovery>>,
    context: &AppContext,
    request: DiscoveryRequest,
) -> Result<String, String> {
    let discovery = discovery
        .ok_or_else(|| "Der konfigurierte Provider unterstützt keine Metadatensuche.".to_owned())?;
    discovery
        .discover(&context.paths, &context.config, request)
        .await
}

#[medi_handler]
async fn my_projects(context: AppContext, _: DiscoverMyProjects) -> Result<String, String> {
    let projects = context
        .project_lookup
        .my_projects(&context.paths, &context.config)
        .await?;
    if projects.is_empty() {
        return Ok("Keine Projekte gefunden.".into());
    }
    Ok(projects
        .into_iter()
        .map(|project| project.to_string())
        .collect::<Vec<_>>()
        .join("\n"))
}

#[medi_handler]
async fn entity(context: AppContext, command: DiscoverEntity) -> Result<String, String> {
    discover_with_provider(
        context.provider_discovery.as_ref(),
        &context,
        DiscoveryRequest::Entity {
            logical_name: command.logical_name,
        },
    )
    .await
}

#[medi_handler]
async fn find(context: AppContext, command: DiscoverFind) -> Result<String, String> {
    discover_with_provider(
        context.provider_discovery.as_ref(),
        &context,
        DiscoveryRequest::Find { text: command.text },
    )
    .await
}

#[medi_handler]
async fn my_resource(context: AppContext, _: DiscoverMyresource) -> Result<String, String> {
    let resource_id = discover_with_provider(
        context.provider_discovery.as_ref(),
        &context,
        DiscoveryRequest::MyResource,
    )
    .await?;
    if resource_id.is_empty() {
        return Err("Provider returned an empty Bookable Resource ID".into());
    }

    let mut config = crate::config::load(&context.paths).map_err(|error| error.to_string())?;
    crate::config::ensure_space(&mut config, &context.active_space)
        .map_err(|error| error.to_string())?;
    crate::config::set_value(
        &mut config,
        &format!("spaces.{}.options.resourceId", context.active_space),
        resource_id.clone(),
    )
    .map_err(|error| error.to_string())?;
    crate::config::save(&context.paths, &config).map_err(|error| error.to_string())?;

    Ok(format!(
        "Bookable Resource gefunden; resourceId = {resource_id} (Space: {}).",
        context.active_space
    ))
}

#[medi_handler]
async fn bindname(context: AppContext, command: DiscoverBindname) -> Result<String, String> {
    discover_with_provider(
        context.provider_discovery.as_ref(),
        &context,
        DiscoveryRequest::BindName {
            entity_logical_name: command.entity_logical_name,
            attribute_logical_name: command.attribute_logical_name,
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{application::ports::provider_discovery::DiscoveryFuture, paths::AppPaths};
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct RecordingDiscovery(Mutex<Option<DiscoveryRequest>>);

    impl ProviderDiscovery for RecordingDiscovery {
        fn discover<'a>(
            &'a self,
            _paths: &'a AppPaths,
            _config: &'a serde_json::Value,
            request: DiscoveryRequest,
        ) -> DiscoveryFuture<'a, String> {
            *self.0.lock().expect("discovery request lock") = Some(request);
            Box::pin(async { Ok("provider result".into()) })
        }
    }

    #[tokio::test]
    async fn metadata_discovery_is_delegated_to_the_configured_provider() {
        let mut context = AppContext::new(AppPaths::for_home(std::env::temp_dir()), json!({}));
        let fake = Arc::new(RecordingDiscovery::default());
        context.provider_discovery = Some(fake.clone());

        let result = discover_with_provider(
            context.provider_discovery.as_ref(),
            &context,
            DiscoveryRequest::Find {
                text: "account".into(),
            },
        )
        .await
        .expect("provider discovery result");

        assert_eq!(result, "provider result");
        assert_eq!(
            *fake.0.lock().expect("discovery request lock"),
            Some(DiscoveryRequest::Find {
                text: "account".into()
            })
        );
    }

    #[tokio::test]
    async fn my_resource_discovery_persists_the_resource_id_in_the_active_space() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().to_path_buf());
        let mut persisted = crate::config::default_config();
        crate::config::ensure_space(&mut persisted, "konplan").expect("create space");
        crate::config::set_value(&mut persisted, "activeSpace", "konplan".into())
            .expect("select space");
        crate::config::save(&paths, &persisted).expect("save initial config");

        let mut context_config = crate::config::for_space(&persisted, "konplan");
        context_config["activeSpace"] = json!("konplan");
        let mut context = AppContext::new(paths.clone(), context_config);
        context.active_space = "konplan".into();
        context.provider_discovery = Some(Arc::new(RecordingResourceDiscovery));

        let output = my_resource(context, DiscoverMyresource)
            .await
            .expect("resource discovery succeeds");
        let saved = crate::config::load(&paths).expect("load saved config");

        assert_eq!(
            saved["spaces"]["konplan"]["options"]["resourceId"],
            "a4fefb36-d47f-ea11-a811-000d3a65259b",
            "saved config: {saved:#}"
        );
        assert!(output.contains("a4fefb36-d47f-ea11-a811-000d3a65259b"));
    }

    struct RecordingResourceDiscovery;

    impl ProviderDiscovery for RecordingResourceDiscovery {
        fn discover<'a>(
            &'a self,
            _paths: &'a AppPaths,
            _config: &'a serde_json::Value,
            request: DiscoveryRequest,
        ) -> DiscoveryFuture<'a, String> {
            Box::pin(async move {
                assert_eq!(request, DiscoveryRequest::MyResource);
                Ok("a4fefb36-d47f-ea11-a811-000d3a65259b".into())
            })
        }
    }

    #[tokio::test]
    async fn metadata_discovery_reports_when_provider_lacks_the_capability() {
        let context = AppContext::new(AppPaths::for_home(std::env::temp_dir()), json!({}));

        let result = discover_with_provider(None, &context, DiscoveryRequest::MyResource).await;

        assert_eq!(
            result,
            Err("Der konfigurierte Provider unterstützt keine Metadatensuche.".into())
        );
    }
}

medi_module! {
    manifest discover_commands;
    commands {
        crate::commands::discover::DiscoverMyProjects => crate::commands::discover::my_projects;
        crate::commands::discover::DiscoverEntity => crate::commands::discover::entity;
        crate::commands::discover::DiscoverFind => crate::commands::discover::find;
        crate::commands::discover::DiscoverMyresource => crate::commands::discover::my_resource;
        crate::commands::discover::DiscoverBindname => crate::commands::discover::bindname;
    }
}
