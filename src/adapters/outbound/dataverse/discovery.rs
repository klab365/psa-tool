//! Metadata discovery implementation for the Dataverse provider.

use super::{DataverseProvider, mapping};
use crate::{
    application::ports::provider_discovery::{
        DiscoveryFuture, DiscoveryRequest, ProviderDiscovery,
    },
    paths::AppPaths,
};
use serde_json::Value;

async fn raw(paths: &AppPaths, config: &Value, path: &str) -> Result<String, String> {
    let response = mapping::client(paths, config)
        .await?
        .get(path, false)
        .await
        .map_err(|error| error.to_string())?;
    serde_json::to_string_pretty(&response).map_err(|error| error.to_string())
}

async fn entity(paths: &AppPaths, config: &Value, logical_name: &str) -> Result<String, String> {
    let client = mapping::client(paths, config).await?;
    let metadata = client
        .get(
            &format!(
                "/EntityDefinitions(LogicalName='{logical_name}')?$select=LogicalName,EntitySetName,PrimaryIdAttribute,PrimaryNameAttribute"
            ),
            false,
        )
        .await
        .map_err(|error| error.to_string())?;
    let attrs = client
        .get(
            &format!(
                "/EntityDefinitions(LogicalName='{logical_name}')/Attributes?$select=LogicalName,AttributeType"
            ),
            false,
        )
        .await
        .map_err(|error| error.to_string())?;
    let mut attributes: Vec<String> = attrs["value"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|attr| {
            Some(format!(
                "{:<40} {}",
                attr["LogicalName"].as_str()?,
                attr["AttributeType"].as_str()?
            ))
        })
        .collect();
    attributes.sort();
    let mut output = serde_json::to_string_pretty(&metadata).map_err(|error| error.to_string())?;
    output.push_str("\n\nAttribute:\n");
    for attribute in attributes {
        output.push_str(&format!("  {attribute}\n"));
    }
    Ok(output)
}

impl ProviderDiscovery for DataverseProvider {
    fn discover<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
        request: DiscoveryRequest,
    ) -> DiscoveryFuture<'a, String> {
        Box::pin(async move {
            match request {
                DiscoveryRequest::Entity { logical_name } => {
                    entity(paths, config, &logical_name).await
                }
                DiscoveryRequest::Find { text } => {
                    let escaped_text = text.replace('\'', "''");
                    raw(
                        paths,
                        config,
                        &format!(
                            "/EntityDefinitions?$select=LogicalName,EntitySetName,DisplayName&$filter=contains(LogicalName,'{escaped_text}')"
                        ),
                    )
                    .await
                }
                DiscoveryRequest::MyResource => raw(paths, config, "/WhoAmI").await,
                DiscoveryRequest::BindName {
                    entity_logical_name,
                    attribute_logical_name,
                } => {
                    raw(
                        paths,
                        config,
                        &format!(
                            "/EntityDefinitions(LogicalName='{entity_logical_name}')/Attributes(LogicalName='{attribute_logical_name}')/Microsoft.Dynamics.CRM.LookupAttributeMetadata?$select=SchemaName,LogicalName"
                        ),
                    )
                    .await
                }
            }
        })
    }
}
