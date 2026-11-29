//! Space management use cases.

use crate::{commands::AppContext, config};
use medi_rs::{MediCommand, medi_handler, medi_module};

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct CreateSpace {
    pub id: String,
    pub name: String,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct ListSpaces;

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct UseSpace {
    pub id: String,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct CurrentSpace;

#[medi_handler]
async fn create_space(context: AppContext, command: CreateSpace) -> Result<String, String> {
    if command.name.trim().is_empty() {
        return Err("Space name must not be empty.".into());
    }
    if command.id.is_empty()
        || !command
            .id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(
            "Space IDs must contain only lowercase ASCII letters, digits, and hyphens.".into(),
        );
    }
    context
        .spaces
        .create(&command.id, &command.name)
        .map_err(|error| format!("Could not create space: {error}"))?;
    Ok(format!("Created space '{}' ({})", command.name, command.id))
}

#[medi_handler]
async fn list_spaces(context: AppContext, _: ListSpaces) -> Result<String, String> {
    let spaces = context.spaces.list()?;
    Ok(spaces
        .into_iter()
        .map(|space| {
            if space.id == context.active_space {
                format!("* {} ({})", space.name, space.id)
            } else {
                format!("  {} ({})", space.name, space.id)
            }
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

#[medi_handler]
async fn use_space(context: AppContext, command: UseSpace) -> Result<String, String> {
    if !context.spaces.exists(&command.id)? {
        return Err(format!("Space '{}' does not exist", command.id));
    }
    let mut config_value = config::load(&context.paths).map_err(|error| error.to_string())?;
    config::ensure_space(&mut config_value, &command.id).map_err(|error| error.to_string())?;
    config::set_value(&mut config_value, "activeSpace", command.id.clone())
        .map_err(|error| error.to_string())?;
    config::save(&context.paths, &config_value).map_err(|error| error.to_string())?;
    Ok(format!("Active space set to '{}'", command.id))
}

#[medi_handler]
async fn current_space(context: AppContext, _: CurrentSpace) -> Result<String, String> {
    let spaces = context.spaces.list()?;
    let active = spaces
        .into_iter()
        .find(|space| space.id == context.active_space)
        .ok_or_else(|| format!("Active space '{}' does not exist", context.active_space))?;
    Ok(format!("{} ({})", active.name, active.id))
}

medi_module! {
    manifest spaces_commands;
    commands {
        crate::commands::spaces::CreateSpace => crate::commands::spaces::create_space;
        crate::commands::spaces::ListSpaces => crate::commands::spaces::list_spaces;
        crate::commands::spaces::UseSpace => crate::commands::spaces::use_space;
        crate::commands::spaces::CurrentSpace => crate::commands::spaces::current_space;
    }
}
