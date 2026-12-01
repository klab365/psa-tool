//! Configuration use cases.

use crate::{commands::AppContext, config};
use medi_rs::{MediCommand, medi_handler, medi_module};
use serde_json::Value;

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct ShowConfig;

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct GetConfig {
    pub key: String,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct SetConfig {
    pub key: String,
    pub value: String,
}

#[medi_handler]
async fn show_config(context: AppContext, _: ShowConfig) -> Result<String, String> {
    let config = config::load(&context.paths).map_err(|error| error.to_string())?;
    serde_json::to_string_pretty(&config).map_err(|error| error.to_string())
}

#[medi_handler]
async fn get_config(context: AppContext, command: GetConfig) -> Result<String, String> {
    let value = command
        .key
        .split('.')
        .try_fold(&context.config, |value, key| value.get(key));
    Ok(value
        .map(Value::to_string)
        .unwrap_or("null".into())
        .trim_matches('"')
        .to_owned())
}

#[medi_handler]
async fn set_config(context: AppContext, command: SetConfig) -> Result<String, String> {
    let mut config = config::load(&context.paths).map_err(|error| error.to_string())?;
    match command.key.as_str() {
        "activeSpace" => {
            config::ensure_space(&mut config, &command.value).map_err(|error| error.to_string())?;
            config::set_value(&mut config, "activeSpace", command.value.clone())
                .map_err(|error| error.to_string())?;
        }
        "provider" => {
            config::ensure_space(&mut config, &context.active_space)
                .map_err(|error| error.to_string())?;
            command
                .value
                .parse::<crate::application::provider::Provider>()
                .map_err(|error| error.to_string())?;
            if config::provider_for_space(&config, &context.active_space) != command.value {
                config["spaces"][&context.active_space]["options"] = serde_json::json!({});
            }
            let key = format!("spaces.{}.provider", context.active_space);
            config::set_value(&mut config, &key, command.value.clone())
                .map_err(|error| error.to_string())?;
            config::ensure_space(&mut config, &context.active_space)
                .map_err(|error| error.to_string())?;
        }
        "defaultProvider" => {
            config::ensure_space(&mut config, "default").map_err(|error| error.to_string())?;
            command
                .value
                .parse::<crate::application::provider::Provider>()
                .map_err(|error| error.to_string())?;
            config::set_value(
                &mut config,
                "spaces.default.provider",
                command.value.clone(),
            )
            .map_err(|error| error.to_string())?;
            config::ensure_space(&mut config, "default").map_err(|error| error.to_string())?;
        }
        _ => {
            config::ensure_space(&mut config, &context.active_space)
                .map_err(|error| error.to_string())?;
            let key = format!("spaces.{}.options.{}", context.active_space, command.key);
            config::set_value(&mut config, &key, command.value.clone())
                .map_err(|error| error.to_string())?;
        }
    }
    config::save(&context.paths, &config).map_err(|error| error.to_string())?;
    Ok(format!(
        "{} = {} (space: {})",
        command.key, command.value, context.active_space
    ))
}

medi_module! {
    manifest config_commands;
    commands {
        crate::commands::config::ShowConfig => crate::commands::config::show_config;
        crate::commands::config::GetConfig => crate::commands::config::get_config;
        crate::commands::config::SetConfig => crate::commands::config::set_config;
    }
}
