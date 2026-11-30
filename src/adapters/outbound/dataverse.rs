//! Dataverse implementation of the time-entry provider port.

pub mod auth;
pub mod client;
pub mod discovery;
pub mod mapping;
pub mod project_search;
pub use client::{Client, DataverseError};

use crate::{
    application::ports::{
        project_task_lookup::{LookupFuture, ProjectTaskLookup},
        provider_administration::{
            LoginRequest, LoginResult, ProviderAdministration, ProviderCheck,
        },
        time_entry_provider::{
            ProviderFuture, ProviderTimeEntry, PushOperation, TimeEntryProvider,
        },
    },
    domain::remote_id::{ProviderId, ProviderRemoteId},
    model::TimeEntry,
    paths::AppPaths,
};
use serde_json::Value;

#[derive(Debug, Default)]
pub struct DataverseProvider;

impl TimeEntryProvider for DataverseProvider {
    fn provider_id(&self) -> ProviderId {
        ProviderId::new("dataverse")
    }

    fn push<'a>(
        &'a self,
        operation: PushOperation,
        paths: &'a AppPaths,
        config: &'a Value,
    ) -> ProviderFuture<'a, Option<ProviderRemoteId>> {
        Box::pin(async move {
            let client = mapping::client(paths, config).await?;
            let mapping_config = &config["mapping"];
            match operation {
                PushOperation::Create(entry) => {
                    let response = client
                        .post(
                            mapping::value(mapping_config, "/timeEntryEntitySet"),
                            &mapping::entry_body(&entry, config),
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    let remote_id = response[mapping::value(mapping_config, "/timeEntryIdField")]
                        .as_str()
                        .filter(|id| !id.is_empty())
                        .ok_or_else(|| {
                            "Dataverse create response did not contain a time-entry ID".to_owned()
                        })?;
                    Ok(Some(ProviderRemoteId::new(
                        space_id(config),
                        self.provider_id(),
                        remote_id,
                    )))
                }
                PushOperation::Update { remote_id, entry } => {
                    client
                        .patch(
                            mapping::value(mapping_config, "/timeEntryEntitySet"),
                            &remote_id.value,
                            &mapping::entry_body(&entry, config),
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    Ok(Some(remote_id))
                }
                PushOperation::Delete { remote_id } => {
                    client
                        .delete(
                            mapping::value(mapping_config, "/timeEntryEntitySet"),
                            &remote_id.value,
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    Ok(None)
                }
            }
        })
    }

    fn pull<'a>(
        &'a self,
        from: &'a str,
        to: &'a str,
        paths: &'a AppPaths,
        config: &'a Value,
    ) -> ProviderFuture<'a, Vec<ProviderTimeEntry>> {
        Box::pin(async move {
            if mapping::value(config, "/resourceId").is_empty() {
                return Err(
                    "resourceId ist nicht gesetzt. Zuerst 'worklog discover myresource' ausführen."
                        .into(),
                );
            }
            let fields = &config["mapping"];
            let date_filter =
                mapping::date_range_filter(mapping::value(fields, "/dateField"), from, to, fields)?;
            let filter = format!(
                "{} eq {} and {date_filter}",
                mapping::value(fields, "/resourceLookupValueField"),
                mapping::value(config, "/resourceId"),
            );
            let select = [
                "/timeEntryIdField",
                "/dateField",
                "/durationField",
                "/descriptionField",
                "/projectLookupValueField",
                "/taskLookupValueField",
                "/entryStatusField",
            ]
            .map(|path| mapping::value(fields, path))
            .join(",");
            let query = format!(
                "/{}?$filter={filter}&$select={select}&$orderby={} asc",
                mapping::value(fields, "/timeEntryEntitySet"),
                mapping::value(fields, "/dateField")
            );
            let data = mapping::client(paths, config)
                .await?
                .get(&query, true)
                .await
                .map_err(|error| error.to_string())?;

            data["value"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|row| remote_entry(row, fields, &space_id(config)))
                .collect()
        })
    }
}

impl ProjectTaskLookup for DataverseProvider {
    fn projects<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
        query: &'a str,
    ) -> LookupFuture<'a, Vec<project_search::LookupItem>> {
        Box::pin(async move { project_search::projects(paths, config, query).await })
    }

    fn tasks<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
        project_id: Option<&'a str>,
        query: &'a str,
    ) -> LookupFuture<'a, Vec<project_search::LookupItem>> {
        Box::pin(async move { project_search::tasks(paths, config, project_id, query).await })
    }

    fn my_projects<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
    ) -> LookupFuture<'a, Vec<project_search::LookupItem>> {
        Box::pin(async move { project_search::my_projects(paths, config).await })
    }
}

impl ProviderAdministration for DataverseProvider {
    fn login<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
        request: LoginRequest,
    ) -> ProviderFuture<'a, LoginResult> {
        Box::pin(async move {
            let client = Client::new_with_browser(
                paths,
                config,
                true,
                request.device_code,
                request.browser.as_deref(),
            )
            .await
            .map_err(|error| error.to_string())?;
            let identity = client
                .get("/WhoAmI", false)
                .await
                .map_err(|error| error.to_string())?;
            Ok(LoginResult {
                organization_label: "BusinessUnit".into(),
                organization_id: identity["BusinessUnitId"].as_str().map(str::to_owned),
                user_id: identity["UserId"].as_str().unwrap_or("?").to_owned(),
            })
        })
    }

    fn logout(&self, paths: &AppPaths) -> Result<(), String> {
        auth::logout(paths).map_err(|error| error.to_string())
    }

    fn is_authenticated(&self, paths: &AppPaths) -> bool {
        paths.token_cache_file.exists()
    }

    fn configuration_checks(&self, config: &Value) -> Vec<ProviderCheck> {
        let check = |ok: bool, label: &str, hint: &str| ProviderCheck {
            ok,
            label: label.to_owned(),
            hint: hint.to_owned(),
        };
        let environment = mapping::value(config, "/environmentUrl");
        let client_id = mapping::value(config, "/clientId");
        let resource_id = mapping::value(config, "/resourceId");
        let timezone = mapping::value(config, "/mapping/timezone");
        vec![
            check(
                !environment.is_empty(),
                "environmentUrl gesetzt",
                "worklog config set environmentUrl <URL>",
            ),
            check(
                !client_id.is_empty(),
                "clientId gesetzt",
                "worklog config set clientId <ID>",
            ),
            check(
                !resource_id.is_empty(),
                "resourceId gesetzt",
                "worklog discover myresource",
            ),
            check(
                timezone.parse::<chrono_tz::Tz>().is_ok(),
                &format!("Zeitzone gültig ({timezone})"),
                "worklog config set mapping.timezone <IANA>",
            ),
        ]
    }

    fn can_check_connection(&self, config: &Value) -> bool {
        !mapping::value(config, "/environmentUrl").is_empty()
    }

    fn check_connection<'a>(
        &'a self,
        paths: &'a AppPaths,
        config: &'a Value,
    ) -> ProviderFuture<'a, String> {
        Box::pin(async move {
            let client = mapping::client(paths, config).await?;
            let identity = client
                .get("/WhoAmI", false)
                .await
                .map_err(|error| error.to_string())?;
            Ok(identity["UserId"].as_str().unwrap_or("?").to_owned())
        })
    }
}

fn space_id(config: &Value) -> String {
    let space_id = mapping::value(config, "/activeSpace");
    if space_id.is_empty() {
        "default".to_owned()
    } else {
        space_id.to_owned()
    }
}

fn remote_entry(row: &Value, config: &Value, space_id: &str) -> Result<ProviderTimeEntry, String> {
    let remote_id = row[mapping::value(config, "/timeEntryIdField")]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "Dataverse time-entry response did not contain an ID".to_owned())?
        .to_owned();
    let raw_date = row[mapping::value(config, "/dateField")]
        .as_str()
        .unwrap_or_default();
    let entry = TimeEntry {
        id: 0,
        space_id: space_id.to_owned(),
        work_date: mapping::local_date(raw_date, config),
        project_id: row[mapping::value(config, "/projectLookupValueField")]
            .as_str()
            .map(str::to_owned),
        project_name: formatted_value(row, config, "/projectLookupValueField"),
        local_project_id: None,
        task_id: row[mapping::value(config, "/taskLookupValueField")]
            .as_str()
            .map(str::to_owned),
        task_name: formatted_value(row, config, "/taskLookupValueField"),
        local_task_id: None,
        hours: row[mapping::value(config, "/durationField")]
            .as_f64()
            .unwrap_or(0.)
            / if mapping::value(config, "/durationUnit") == "hours" {
                1.
            } else {
                60.
            },
        description: row[mapping::value(config, "/descriptionField")]
            .as_str()
            .map(str::to_owned),
        remote_id: Some(remote_id.clone()),
        remote_ids: vec![ProviderRemoteId::new(
            space_id,
            ProviderId::new("dataverse"),
            remote_id.clone(),
        )],
        status: "synced".into(),
        entry_status: formatted_value(row, config, "/entryStatusField"),
        error: None,
    };
    Ok(ProviderTimeEntry {
        remote_id: ProviderRemoteId::new(space_id, ProviderId::new("dataverse"), remote_id),
        entry,
    })
}

fn formatted_value(row: &Value, config: &Value, field_path: &str) -> Option<String> {
    let field = mapping::value(config, field_path);
    row[format!("{field}@OData.Community.Display.V1.FormattedValue")]
        .as_str()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reports_provider_configuration_health() {
        let default_config =
            json!({"spaces": {"default": {"provider": "dataverse", "options": {}}}});
        let config = crate::config::for_space(&default_config, "default");
        let checks = DataverseProvider.configuration_checks(&config);
        assert!(!checks[0].ok);
        assert!(checks[1].ok);
        assert!(!checks[2].ok);
        assert!(checks[3].ok);
    }

    #[test]
    fn maps_remote_values_and_converts_minutes_to_hours() {
        let config = json!({
            "timeEntryIdField": "id",
            "dateField": "date",
            "durationField": "minutes",
            "durationUnit": "minutes",
            "descriptionField": "description",
            "projectLookupValueField": "_project_value",
            "taskLookupValueField": "_task_value",
            "entryStatusField": "status"
        });
        let row = json!({
            "id": "remote-1",
            "date": "2026-09-01T00:00:00Z",
            "minutes": 90,
            "description": "Analysis",
            "_project_value": "p-1",
            "_project_value@OData.Community.Display.V1.FormattedValue": "Project",
            "_task_value": "t-1",
            "_task_value@OData.Community.Display.V1.FormattedValue": "Task",
            "status@OData.Community.Display.V1.FormattedValue": "Approved"
        });

        let mapped = remote_entry(&row, &config, "default").expect("remote entry is valid");
        assert_eq!(mapped.remote_id.value, "remote-1");
        assert_eq!(mapped.entry.hours, 1.5);
        assert_eq!(mapped.entry.project_name.as_deref(), Some("Project"));
        assert_eq!(mapped.entry.task_name.as_deref(), Some("Task"));
        assert_eq!(mapped.entry.entry_status.as_deref(), Some("Approved"));
    }
}
