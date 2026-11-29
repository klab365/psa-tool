//! Authentication use cases.

use crate::{application::ports::provider_administration::LoginRequest, commands::AppContext};
use medi_rs::{MediCommand, medi_handler, medi_module};

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct Login {
    pub device_code: bool,
    pub web: Option<String>,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct Logout;

#[medi_handler]
async fn login(context: AppContext, command: Login) -> Result<String, String> {
    let identity = context
        .provider_admin
        .login(
            &context.paths,
            &context.config,
            LoginRequest {
                device_code: command.device_code,
                browser: command.web,
            },
        )
        .await?;
    Ok(format!(
        "Angemeldet. {}Id={} UserId={}",
        identity.organization_label,
        identity.organization_id.as_deref().unwrap_or("null"),
        identity.user_id
    ))
}

#[medi_handler]
async fn logout(context: AppContext, _: Logout) -> Result<String, String> {
    context.provider_admin.logout(&context.paths)?;
    Ok("Abgemeldet.".into())
}

medi_module! {
    manifest auth_commands;
    commands {
        crate::commands::auth::Login => crate::commands::auth::login;
        crate::commands::auth::Logout => crate::commands::auth::logout;
    }
}
