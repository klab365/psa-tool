use crate::paths::AppPaths;
use serde_json::{Map, Value, json};
use std::fs;
use std::io;

pub const SAMPLE_CLIENT_ID: &str = "51f81489-12ee-4a9e-aaae-a2591f45987d";

pub fn default_config() -> Value {
    json!({
        "activeSpace": "default",
        "spaces": {
            "default": {
                "provider": "local",
                "options": {}
            }
        }
    })
}

fn default_dataverse_options() -> Value {
    json!({
        "tenantId": "",
        "clientId": SAMPLE_CLIENT_ID,
        "environmentUrl": "",
        "resourceId": "",
        "mapping": {
                        "timeEntryEntitySet": "msdyn_timeentries",
                        "timeEntryIdField": "msdyn_timeentryid",
                        "dateField": "msdyn_date",
                        "dateOnly": false,
                        "timezone": "UTC",
                        "durationField": "msdyn_duration",
                        "durationUnit": "minutes",
                        "descriptionField": "msdyn_externaldescription",
                        "entryStatusField": "msdyn_entrystatus",
                        "projectLookupField": "msdyn_project",
                        "projectLookupBind": "msdyn_project@odata.bind",
                        "projectLookupValueField": "_msdyn_project_value",
                        "taskLookupField": "msdyn_projecttask",
                        "taskLookupBind": "msdyn_projectTask@odata.bind",
                        "taskLookupValueField": "_msdyn_projecttask_value",
                        "resourceLookupField": "msdyn_bookableresource",
                        "resourceLookupBind": "msdyn_bookableresource@odata.bind",
                        "resourceLookupValueField": "_msdyn_bookableresource_value",
                        "projectEntitySet": "msdyn_projects",
                        "projectIdField": "msdyn_projectid",
                        "projectNameField": "msdyn_subject",
                        "projectStateField": "statecode",
                        "projectActiveValue": "0",
                        "taskEntitySet": "msdyn_projecttasks",
                        "taskIdField": "msdyn_projecttaskid",
                        "taskNameField": "msdyn_subject",
                        "taskProjectLookupField": "_msdyn_project_value",
                        "restrictToMyProjects": true,
                        "myProjectsEntitySet": "msdyn_projectteams",
                        "myProjectsResourceValueField": "_msdyn_bookableresourceid_value",
                        "myProjectsProjectValueField": "_msdyn_project_value",
                        "myProjectsStateField": "statecode",
                        "myProjectsStateValue": "0",
                        "restrictToMyTasks": true,
                        "myTasksEntitySet": "msdyn_resourceassignments",
                        "myTasksResourceValueField": "_msdyn_bookableresourceid_value",
            "myTasksProjectValueField": "_msdyn_projectid_value"
        }
    })
}

/// Applies the same recursive defaulting behaviour as Python's `_deep_merge`.
pub fn deep_merge(base: &Value, override_value: &Value) -> Value {
    match (base, override_value) {
        (Value::Object(base), Value::Object(override_value)) => {
            let mut merged = base.clone();
            for (key, value) in override_value {
                let result = merged
                    .get(key)
                    .map(|existing| deep_merge(existing, value))
                    .unwrap_or_else(|| value.clone());
                merged.insert(key.clone(), result);
            }
            Value::Object(merged)
        }
        (_, value) => value.clone(),
    }
}

/// Returns the provider selected for a space, retaining the legacy fallback.
pub fn provider_for_space(config: &Value, space_id: &str) -> String {
    config
        .pointer(&format!("/spaces/{space_id}/provider"))
        .and_then(Value::as_str)
        .or_else(|| config.get("defaultProvider").and_then(Value::as_str))
        .unwrap_or("local")
        .to_owned()
}

/// Flattens a space's provider options for application ports and adapters.
pub fn for_space(config: &Value, space_id: &str) -> Value {
    let provider = provider_for_space(config, space_id);
    let local_options = config
        .pointer(&format!("/spaces/{space_id}/options"))
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    let mut effective = if provider == "dataverse" {
        deep_merge(&default_dataverse_options(), &local_options)
    } else {
        local_options
    };
    effective["activeSpace"] = Value::String(space_id.to_owned());
    effective["provider"] = Value::String(provider);
    effective
}

fn default_provider_options(provider: &str) -> Value {
    if provider == "dataverse" {
        default_dataverse_options()
    } else {
        Value::Object(Map::new())
    }
}

/// Ensures a space has a provider and a complete default options object before
/// a setting is written to it.
pub fn ensure_space(config: &mut Value, space_id: &str) -> Result<(), ConfigError> {
    let provider = provider_for_space(config, space_id);
    let spaces = config
        .get_mut("spaces")
        .and_then(Value::as_object_mut)
        .ok_or(ConfigError::InvalidConfig)?;
    let space = spaces
        .entry(space_id.to_owned())
        .or_insert_with(|| json!({}));
    let space = space.as_object_mut().ok_or(ConfigError::InvalidConfig)?;
    space
        .entry("provider")
        .or_insert_with(|| Value::String(provider.clone()));
    let options = space
        .entry("options")
        .or_insert_with(|| default_provider_options(&provider));
    if provider == "dataverse" {
        *options = deep_merge(&default_dataverse_options(), options);
    }
    if !space.get("options").is_some_and(Value::is_object) {
        return Err(ConfigError::InvalidConfig);
    }
    Ok(())
}

pub fn load(paths: &AppPaths) -> Result<Value, ConfigError> {
    paths.ensure_app_dir()?;
    if !paths.config_file.exists() {
        return Ok(default_config());
    }
    let raw = fs::read_to_string(&paths.config_file)?;
    let user_config: Value = serde_json::from_str(&raw)?;
    let config = deep_merge(&default_config(), &migrate(user_config.clone()));
    validate(&config)?;
    if config != user_config {
        save(paths, &config)?;
    }
    Ok(config)
}

/// Moves legacy flat and `spaces.<id>.dataverse` settings into provider options
/// and repairs known-invalid mappings persisted by earlier releases.
fn migrate(mut config: Value) -> Value {
    let Some(root) = config.as_object_mut() else {
        return config;
    };
    let legacy_provider = root
        .remove("defaultProvider")
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| "local".to_owned());
    let mut legacy_options = Map::new();
    for key in [
        "tenantId",
        "clientId",
        "environmentUrl",
        "resourceId",
        "mapping",
    ] {
        if let Some(value) = root.remove(key) {
            legacy_options.insert(key.to_owned(), value);
        }
    }

    let mut spaces = root
        .remove("spaces")
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    let default_space = spaces
        .entry("default".to_owned())
        .or_insert_with(|| json!({}));
    let Some(default_space) = default_space.as_object_mut() else {
        return config;
    };
    let default_provider = default_space
        .get("provider")
        .and_then(Value::as_str)
        .unwrap_or(&legacy_provider)
        .to_owned();
    default_space.insert("provider".into(), Value::String(default_provider.clone()));

    for (space_id, space) in &mut spaces {
        let Some(space) = space.as_object_mut() else {
            continue;
        };
        if !space.contains_key("provider") {
            space.insert("provider".into(), Value::String(default_provider.clone()));
        }
        let legacy_provider_options = space
            .remove("dataverse")
            .unwrap_or_else(|| Value::Object(Map::new()));
        let mut options = deep_merge(
            &legacy_provider_options,
            &space
                .remove("options")
                .unwrap_or_else(|| Value::Object(Map::new())),
        );
        if space_id == "default" {
            options = deep_merge(&Value::Object(legacy_options.clone()), &options);
        } else if let Some(mapping) = legacy_options.get("mapping") {
            let local_mapping = options
                .get("mapping")
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new()));
            options["mapping"] = deep_merge(mapping, &local_mapping);
        }
        space.insert("options".into(), options);
    }

    root.insert("spaces".into(), Value::Object(spaces));
    migrate_mapping_values(&mut config);
    config
}

fn migrate_mapping_values(config: &mut Value) {
    let Some(spaces) = config.get_mut("spaces").and_then(Value::as_object_mut) else {
        return;
    };
    for space in spaces.values_mut() {
        let Some(mapping) = space
            .get_mut("options")
            .and_then(|options| options.get_mut("mapping"))
            .and_then(Value::as_object_mut)
        else {
            continue;
        };
        // `msdyn_resourceassignment` uses `msdyn_bookableresourceid` and
        // `msdyn_projectid` as lookups, unlike `msdyn_projectteam` which uses
        // `msdyn_bookableresourceid` and `msdyn_project`.
        if mapping
            .get("myTasksResourceValueField")
            .and_then(Value::as_str)
            == Some("_msdyn_bookableresource_value")
        {
            mapping.insert(
                "myTasksResourceValueField".into(),
                Value::String("_msdyn_bookableresourceid_value".into()),
            );
        }
        if mapping
            .get("myTasksProjectValueField")
            .and_then(Value::as_str)
            == Some("_msdyn_project_value")
        {
            mapping.insert(
                "myTasksProjectValueField".into(),
                Value::String("_msdyn_projectid_value".into()),
            );
        }
    }
}

fn validate(config: &Value) -> Result<(), ConfigError> {
    let spaces = config
        .get("spaces")
        .and_then(Value::as_object)
        .ok_or(ConfigError::InvalidConfig)?;
    for space in spaces.values() {
        let provider = space
            .get("provider")
            .and_then(Value::as_str)
            .ok_or(ConfigError::InvalidProvider)?;
        provider
            .parse::<crate::application::provider::Provider>()
            .map_err(|error| ConfigError::UnsupportedProvider(error.0))?;
        if !space.get("options").is_some_and(Value::is_object) {
            return Err(ConfigError::InvalidConfig);
        }
    }
    Ok(())
}

pub fn save(paths: &AppPaths, config: &Value) -> Result<(), ConfigError> {
    validate(config)?;
    paths.ensure_app_dir()?;
    let content = serde_json::to_string_pretty(config)?;
    fs::write(&paths.config_file, content)?;
    restrict_to_owner(&paths.config_file)?;
    Ok(())
}

/// Mirrors `worklog config set`: command-line values are deliberately stored as strings.
pub fn set_value(config: &mut Value, dotted_key: &str, value: String) -> Result<(), ConfigError> {
    if dotted_key.is_empty() {
        return Err(ConfigError::InvalidKey);
    }

    let parts: Vec<_> = dotted_key.split('.').collect();
    let mut current = config.as_object_mut().ok_or(ConfigError::InvalidConfig)?;
    for part in &parts[..parts.len() - 1] {
        if !current.get(*part).is_some_and(Value::is_object) {
            current.insert((*part).to_owned(), Value::Object(Map::new()));
        }
        current = current
            .get_mut(*part)
            .and_then(Value::as_object_mut)
            .ok_or(ConfigError::InvalidConfig)?;
    }
    current.insert(parts[parts.len() - 1].to_owned(), Value::String(value));
    Ok(())
}

#[cfg(unix)]
fn restrict_to_owner(path: &std::path::Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict_to_owner(_path: &std::path::Path) -> io::Result<()> {
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("could not read or write configuration: {0}")]
    Io(#[from] io::Error),
    #[error("configuration is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("configuration root must be an object")]
    InvalidConfig,
    #[error("configuration key must not be empty")]
    InvalidKey,
    #[error("provider must be a string")]
    InvalidProvider,
    #[error("unsupported provider '{0}'; supported providers: local, dataverse")]
    UnsupportedProvider(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_grouped_by_space_and_provider() {
        let config = default_config();
        assert_eq!(config["activeSpace"], "default");
        assert_eq!(config["spaces"]["default"]["provider"], "local");
        assert_eq!(config["spaces"]["default"]["options"], json!({}));
        let dataverse = for_space(
            &json!({"spaces": {"default": {"provider": "dataverse", "options": {}}}}),
            "default",
        );
        assert_eq!(dataverse["clientId"], SAMPLE_CLIENT_ID);
        assert_eq!(
            dataverse["mapping"]["timeEntryEntitySet"],
            "msdyn_timeentries"
        );
    }

    #[test]
    fn loading_a_legacy_file_exposes_the_normalized_space_structure() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().to_path_buf());
        fs::create_dir_all(&paths.config_dir).expect("create config directory");
        fs::write(
            &paths.config_file,
            json!({
                "defaultProvider": "dataverse",
                "activeSpace": "default",
                "environmentUrl": "https://legacy.example"
            })
            .to_string(),
        )
        .expect("write legacy config");

        let config = load(&paths).expect("load and migrate legacy config");

        assert_eq!(config["spaces"]["default"]["provider"], "dataverse");
        assert_eq!(
            config["spaces"]["default"]["options"]["environmentUrl"],
            "https://legacy.example"
        );
        assert!(config.get("environmentUrl").is_none());
        let persisted: Value = serde_json::from_str(
            &fs::read_to_string(&paths.config_file).expect("read migrated config"),
        )
        .expect("migrated config is valid JSON");
        assert!(persisted.get("environmentUrl").is_none());
        assert_eq!(
            persisted["spaces"]["default"]["options"]["environmentUrl"],
            "https://legacy.example"
        );
    }

    #[test]
    fn migrates_legacy_flat_dataverse_configuration_into_default_space() {
        let migrated = migrate(json!({
            "defaultProvider": "dataverse",
            "activeSpace": "default",
            "tenantId": "legacy-tenant",
            "environmentUrl": "https://legacy.example",
            "mapping": {"timezone": "Europe/Zurich"}
        }));
        let config = deep_merge(&default_config(), &migrated);
        validate(&config).expect("migrated config is valid");
        assert_eq!(
            config["spaces"]["default"]["options"]["tenantId"],
            "legacy-tenant"
        );
        assert_eq!(
            config["spaces"]["default"]["options"]["environmentUrl"],
            "https://legacy.example"
        );
        assert_eq!(
            config["spaces"]["default"]["options"]["mapping"]["timezone"],
            "Europe/Zurich"
        );
        assert!(config.get("tenantId").is_none());
    }

    #[test]
    fn migrates_space_dataverse_options_and_preserves_legacy_shared_mapping() {
        let migrated = migrate(json!({
            "defaultProvider": "dataverse",
            "tenantId": "default-tenant",
            "mapping": {"timezone": "Europe/Zurich"},
            "spaces": {
                "konplan": {
                    "provider": "dataverse",
                    "dataverse": {"environmentUrl": "https://konplan.example"}
                }
            }
        }));
        let config = deep_merge(&default_config(), &migrated);
        let konplan = for_space(&config, "konplan");
        assert_eq!(konplan["environmentUrl"], "https://konplan.example");
        assert_eq!(konplan["tenantId"], "");
        assert_eq!(konplan["mapping"]["timezone"], "Europe/Zurich");
        assert_eq!(
            config["spaces"]["default"]["options"]["tenantId"],
            "default-tenant"
        );
    }

    #[test]
    fn provider_and_options_are_selected_per_space_without_credential_inheritance() {
        let config = deep_merge(
            &default_config(),
            &json!({
                "spaces": {
                    "default": {"options": {"environmentUrl": "https://default.example"}},
                    "konplan": {
                        "provider": "dataverse",
                        "options": {"environmentUrl": "https://konplan.example"}
                    }
                }
            }),
        );
        let konplan = for_space(&config, "konplan");
        assert_eq!(provider_for_space(&config, "konplan"), "dataverse");
        assert_eq!(konplan["provider"], "dataverse");
        assert_eq!(konplan["environmentUrl"], "https://konplan.example");
        assert_eq!(konplan["tenantId"], "");
    }

    #[test]
    fn rejects_unknown_space_provider() {
        let mut config = default_config();
        config["spaces"]["default"]["provider"] = json!("other");
        assert!(matches!(
            validate(&config),
            Err(ConfigError::UnsupportedProvider(_))
        ));
    }

    #[test]
    fn config_set_keeps_cli_value_as_string() {
        let mut config = default_config();
        set_value(
            &mut config,
            "spaces.default.options.mapping.dateOnly",
            "true".to_owned(),
        )
        .unwrap();
        assert_eq!(
            config["spaces"]["default"]["options"]["mapping"]["dateOnly"],
            "true"
        );
    }

    #[test]
    fn migrate_fixes_persisted_my_tasks_lookup_fields_per_space() {
        let migrated = migrate(json!({
            "spaces": {
                "default": {
                    "provider": "dataverse",
                    "options": {
                        "mapping": {
                            "myTasksResourceValueField": "_msdyn_bookableresource_value",
                            "myTasksProjectValueField": "_msdyn_project_value",
                            "myProjectsProjectValueField": "_msdyn_project_value",
                            "taskProjectLookupField": "_msdyn_project_value"
                        }
                    }
                }
            }
        }));
        let config = deep_merge(&default_config(), &migrated);
        let mapping = &config["spaces"]["default"]["options"]["mapping"];
        assert_eq!(
            mapping["myTasksResourceValueField"],
            "_msdyn_bookableresourceid_value"
        );
        assert_eq!(
            mapping["myTasksProjectValueField"],
            "_msdyn_projectid_value"
        );
        assert_eq!(
            mapping["myProjectsProjectValueField"],
            "_msdyn_project_value"
        );
        assert_eq!(mapping["taskProjectLookupField"], "_msdyn_project_value");
    }
}
