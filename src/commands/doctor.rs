//! Health checks for configuration, authentication and the local database.

use crate::commands::AppContext;
use medi_rs::{MediCommand, medi_handler, medi_module};

/// A single health check with its outcome and a hint on how to fix it.
#[derive(Debug, Clone)]
pub struct HealthCheck {
    pub ok: bool,
    pub label: String,
    pub hint: String,
}

/// Result of the `worklog doctor` command.
#[derive(Debug, Clone)]
pub struct DoctorReport {
    pub healthy: bool,
    pub checks: Vec<HealthCheck>,
}

#[derive(MediCommand)]
#[medi_command(return_type = DoctorReport, error_type = String)]
pub struct Doctor;

#[medi_handler]
async fn doctor(context: AppContext, _: Doctor) -> Result<DoctorReport, String> {
    let config = &context.config;
    let mut healthy = true;
    let mut checks = Vec::new();

    fn record(
        healthy: &mut bool,
        checks: &mut Vec<HealthCheck>,
        ok: bool,
        label: String,
        hint: String,
    ) {
        *healthy &= ok;
        checks.push(HealthCheck { ok, label, hint });
    }

    let local_only = config.get("provider").and_then(serde_json::Value::as_str) == Some("local");
    let connection_configured = !local_only && context.provider_admin.can_check_connection(config);
    if !local_only {
        for provider_check in context.provider_admin.configuration_checks(config) {
            record(
                &mut healthy,
                &mut checks,
                provider_check.ok,
                provider_check.label,
                provider_check.hint,
            );
        }
    }

    let logged_in = local_only || context.provider_admin.is_authenticated(&context.paths);
    if !local_only {
        record(
            &mut healthy,
            &mut checks,
            logged_in,
            "Angemeldet (Token-Cache vorhanden)".into(),
            "worklog login".into(),
        );
    }

    match context
        .time_entries
        .list(None, None, true)
        .and_then(|entries| {
            let total = entries.len();
            context
                .sync_state
                .pending()
                .map(|pending| (total, pending.len()))
        }) {
        Ok((total, pending)) => {
            record(
                &mut healthy,
                &mut checks,
                true,
                format!("Datenbank lesbar ({total} Einträge, {pending} ausstehend)"),
                String::new(),
            );
        }
        Err(error) => {
            healthy = false;
            checks.push(HealthCheck {
                ok: false,
                label: format!("Datenbank nicht lesbar: {error}"),
                hint: String::new(),
            });
        }
    }

    if connection_configured && logged_in {
        match context
            .provider_admin
            .check_connection(&context.paths, config)
            .await
        {
            Ok(user) => record(
                &mut healthy,
                &mut checks,
                true,
                format!("Provider erreichbar (UserId={user})"),
                String::new(),
            ),
            Err(error) => {
                healthy = false;
                checks.push(HealthCheck {
                    ok: false,
                    label: format!("Provider nicht erreichbar: {error}"),
                    hint: String::new(),
                });
            }
        }
    }

    Ok(DoctorReport { healthy, checks })
}

medi_module! {
    manifest doctor_commands;
    commands {
        crate::commands::doctor::Doctor => crate::commands::doctor::doctor;
    }
}
