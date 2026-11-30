//! Dataverse field mapping used by the Dataverse provider adapter.
//!
//! These helpers translate between the neutral [`TimeEntry`] model and the
//! configured Dataverse JSON representation.

use super::Client;
use crate::{model::TimeEntry, paths::AppPaths};
use chrono::{DateTime, Duration, NaiveDate, SecondsFormat, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::{Value, json};

/// Reads a dotted config value as a string, defaulting to an empty string.
pub fn value<'a>(config: &'a Value, path: &str) -> &'a str {
    config.pointer(path).and_then(Value::as_str).unwrap_or("")
}

/// Interprets a config value as a boolean, accepting JSON booleans as well as
/// the strings `"true"`/`"false"` written by `worklog config set`.
pub fn config_bool(value: &Value) -> bool {
    value.as_bool().unwrap_or_else(|| {
        value
            .as_str()
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    })
}

/// Converts a Dataverse date value to the local `work_date` string.
pub fn local_date(raw: &str, mapping: &Value) -> String {
    if config_bool(&mapping["dateOnly"]) {
        return raw.get(..10).unwrap_or(raw).to_owned();
    }
    let parsed = DateTime::parse_from_rfc3339(raw).map(|v| v.with_timezone(&Utc));
    let timezone = value(mapping, "/timezone")
        .parse::<Tz>()
        .unwrap_or(chrono_tz::UTC);
    parsed
        .map(|v| v.with_timezone(&timezone).date_naive().to_string())
        .unwrap_or_else(|_| raw.get(..10).unwrap_or(raw).to_owned())
}

/// Builds an OData predicate covering complete local calendar days.
///
/// Dataverse stores date-time fields in UTC, while time entries are displayed
/// and stored locally using `mapping.timezone`. The upper bound is exclusive so
/// entries with fractional seconds on the final day are included as well.
pub fn date_range_filter(
    field: &str,
    from: &str,
    to: &str,
    mapping: &Value,
) -> Result<String, String> {
    if config_bool(&mapping["dateOnly"]) {
        return Ok(format!("{field} ge {from} and {field} le {to}"));
    }

    let from = NaiveDate::parse_from_str(from, "%Y-%m-%d")
        .map_err(|_| format!("Ungültiges Startdatum '{from}' (erwartet YYYY-MM-DD)."))?;
    let to = NaiveDate::parse_from_str(to, "%Y-%m-%d")
        .map_err(|_| format!("Ungültiges Enddatum '{to}' (erwartet YYYY-MM-DD)."))?
        + Duration::days(1);
    let timezone = value(mapping, "/timezone")
        .parse::<Tz>()
        .unwrap_or(chrono_tz::UTC);
    let utc_boundary = |date: NaiveDate| {
        timezone
            .from_local_datetime(&date.and_hms_opt(0, 0, 0).expect("midnight is valid"))
            .earliest()
            .expect("a timezone has a valid midnight")
            .with_timezone(&Utc)
            .to_rfc3339_opts(SecondsFormat::Secs, true)
    };

    Ok(format!(
        "{field} ge {} and {field} lt {}",
        utc_boundary(from),
        utc_boundary(to)
    ))
}

/// Builds the Dataverse request body for a [`TimeEntry`] from the config.
pub fn entry_body(entry: &TimeEntry, config: &Value) -> Value {
    let m = &config["mapping"];
    let mut body = serde_json::Map::new();
    let date = if config_bool(&m["dateOnly"]) {
        entry.work_date.clone()
    } else {
        format!("{}T00:00:00Z", entry.work_date)
    };
    body.insert(value(m, "/dateField").to_owned(), json!(date));
    if value(m, "/durationUnit") == "hours" {
        body.insert(value(m, "/durationField").to_owned(), json!(entry.hours));
    } else {
        // `msdyn_duration` is an Edm.Int32. Keep the rounded minute value an
        // integer in JSON; serializing the intermediate f64 emits e.g. 360.0.
        let minutes = (entry.hours * 60.).round() as i32;
        body.insert(value(m, "/durationField").to_owned(), json!(minutes));
    }
    body.insert(
        value(m, "/descriptionField").to_owned(),
        json!(entry.description),
    );
    for (id, local_id, bind, set) in [
        (
            &entry.project_id,
            entry.local_project_id,
            "/projectLookupBind",
            "/projectEntitySet",
        ),
        (
            &entry.task_id,
            entry.local_task_id,
            "/taskLookupBind",
            "/taskEntitySet",
        ),
    ] {
        if let Some(id) = id {
            body.insert(
                value(m, bind).to_owned(),
                json!(format!("/{}({id})", value(m, set))),
            );
        } else if local_id.is_some() {
            body.insert(value(m, bind).to_owned(), Value::Null);
        }
    }
    if !value(config, "/resourceId").is_empty() {
        body.insert(
            value(m, "/resourceLookupBind").to_owned(),
            json!(format!(
                "/bookableresources({})",
                value(config, "/resourceId")
            )),
        );
    }
    Value::Object(body)
}

/// Creates a Dataverse client using the stored (non-interactive) token.
pub async fn client(paths: &AppPaths, config: &Value) -> Result<Client, String> {
    Client::new(paths, config, false, false)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_config_boolean_and_timezone_match_python_config() {
        let mapping = json!({"dateOnly": "false", "timezone": "Europe/Zurich"});
        assert!(!config_bool(&mapping["dateOnly"]));
        assert_eq!(local_date("2026-08-31T22:00:00Z", &mapping), "2026-09-01");
    }

    #[test]
    fn date_range_uses_local_midnight_boundaries() {
        let mapping = json!({"dateOnly": false, "timezone": "Europe/Zurich"});

        assert_eq!(
            date_range_filter("msdyn_date", "2025-10-13", "2025-10-19", &mapping).unwrap(),
            "msdyn_date ge 2025-10-12T22:00:00Z and msdyn_date lt 2025-10-19T22:00:00Z"
        );
    }

    #[test]
    fn entry_body_clears_remote_lookups_for_local_only_entities() {
        let entry = TimeEntry {
            id: 1,
            space_id: "default".into(),
            work_date: "2026-09-29".into(),
            project_id: None,
            project_name: Some("Local project".into()),
            local_project_id: Some(17),
            task_id: None,
            task_name: None,
            local_task_id: None,
            hours: 1.0,
            description: None,
            remote_id: None,
            remote_ids: Vec::new(),
            status: "modified".into(),
            entry_status: None,
            error: None,
        };
        let defaults = json!({"spaces": {"default": {"provider": "dataverse", "options": {}}}});
        let config = crate::config::for_space(&defaults, "default");
        let body = entry_body(&entry, &config);
        assert!(body["msdyn_project@odata.bind"].is_null());
        assert!(body.get("msdyn_projectTask@odata.bind").is_none());
    }

    #[test]
    fn entry_body_serializes_minute_durations_as_integers() {
        let entry = TimeEntry {
            id: 1,
            space_id: "default".into(),
            work_date: "2026-09-29".into(),
            project_id: None,
            project_name: None,
            local_project_id: None,
            task_id: None,
            task_name: None,
            local_task_id: None,
            hours: 6.0,
            description: None,
            remote_id: None,
            remote_ids: Vec::new(),
            status: "pending".into(),
            entry_status: None,
            error: None,
        };

        let defaults = json!({"spaces": {"default": {"provider": "dataverse", "options": {}}}});
        let config = crate::config::for_space(&defaults, "default");
        let body = entry_body(&entry, &config);

        assert_eq!(body["msdyn_duration"].as_i64(), Some(360));
    }
}
