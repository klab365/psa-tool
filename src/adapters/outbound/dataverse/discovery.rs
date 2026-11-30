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

async fn my_resource(paths: &AppPaths, config: &Value) -> Result<String, String> {
    let client = mapping::client(paths, config).await?;
    let identity = client
        .get("/WhoAmI", false)
        .await
        .map_err(|error| error.to_string())?;
    let user_id = identity["UserId"]
        .as_str()
        .filter(|id| is_guid(id))
        .ok_or_else(|| "Dataverse WhoAmI response did not contain a valid UserId".to_owned())?;
    let resources = client
        .get(
            &format!(
                "/bookableresources?$select=bookableresourceid,name&$filter=_userid_value eq {user_id}"
            ),
            false,
        )
        .await
        .map_err(|error| error.to_string())?;
    resolve_resource_id(&resources)
}

fn resolve_resource_id(resources: &Value) -> Result<String, String> {
    let values = resources["value"].as_array().ok_or_else(|| {
        "Dataverse Bookable Resource response did not contain a value array".to_owned()
    })?;
    match values.as_slice() {
        [] => Err("Für den angemeldeten Dataverse-Benutzer wurde keine Bookable Resource gefunden. Prüfe die Benutzerzuordnung in Dataverse.".into()),
        [resource] => resource["bookableresourceid"]
            .as_str()
            .filter(|id| is_guid(id))
            .map(str::to_owned)
            .ok_or_else(|| "Dataverse Bookable Resource response did not contain a valid bookableresourceid".into()),
        many => {
            let candidates = many
                .iter()
                .filter_map(|resource| {
                    let id = resource["bookableresourceid"].as_str()?;
                    let name = resource["name"].as_str().unwrap_or("(ohne Name)");
                    Some(format!("{name} ({id})"))
                })
                .collect::<Vec<_>>()
                .join(", ");
            Err(format!(
                "Mehrere Bookable Resources sind dem Benutzer zugeordnet; resourceId kann nicht automatisch gewählt werden: {candidates}"
            ))
        }
    }
}

fn is_guid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if [8, 13, 18, 23].contains(&index) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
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
                DiscoveryRequest::MyResource => my_resource(paths, config).await,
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolves_a_single_bookable_resource_for_the_current_user() {
        let resources = json!({
            "value": [{
                "bookableresourceid": "b4fefb36-d47f-ea11-a811-000d3a65259b",
                "name": "Current User"
            }]
        });

        assert_eq!(
            resolve_resource_id(&resources),
            Ok("b4fefb36-d47f-ea11-a811-000d3a65259b".into())
        );
    }

    #[test]
    fn reports_when_the_current_user_has_no_bookable_resource() {
        let error = resolve_resource_id(&json!({"value": []})).unwrap_err();

        assert!(error.contains("keine Bookable Resource gefunden"));
    }

    #[test]
    fn refuses_to_choose_between_multiple_bookable_resources() {
        let error = resolve_resource_id(&json!({
            "value": [
                {"bookableresourceid": "b4fefb36-d47f-ea11-a811-000d3a65259b", "name": "One"},
                {"bookableresourceid": "a4fefb36-d47f-ea11-a811-000d3a65259b", "name": "Two"}
            ]
        }))
        .unwrap_err();

        assert!(error.contains("Mehrere Bookable Resources"));
        assert!(error.contains("One (b4fefb36-d47f-ea11-a811-000d3a65259b)"));
        assert!(error.contains("Two (a4fefb36-d47f-ea11-a811-000d3a65259b)"));
    }
}
