//! Terminal prompts for completing partially specified CLI commands.

use crate::{
    application::ports::{
        project_task_lookup::ProjectTaskLookup, project_task_repository::ProjectTaskRepository,
    },
    dates,
    domain::{project::Project, project_task::LookupItem, task::Task},
    model::TimeEntry,
    paths::AppPaths,
};
use chrono::{Datelike, Local, NaiveDate, Weekday};
use inquire::{Autocomplete, Confirm, CustomUserError, Select, Text};
use serde_json::Value;

fn prompt(label: &str, default: Option<&str>) -> Result<String, String> {
    let question = match default {
        Some(value) => Text::new(label).with_default(value),
        None => Text::new(label),
    };
    question.prompt().map_err(|error| error.to_string())
}

fn prompt_date(default: Option<String>) -> Result<String, String> {
    loop {
        let date = prompt(
            "Datum (YYYY-MM-DD, 01.09., gestern, Montag, +2):",
            default.as_deref(),
        )?;
        match dates::parse_date(&date) {
            Ok(parsed) => return Ok(parsed.to_string()),
            Err(message) => eprintln!("{message}"),
        }
    }
}

fn prompt_hours(default: Option<f64>) -> Result<f64, String> {
    loop {
        let default = default.map(|value| value.to_string());
        let hours = prompt("Stunden:", default.as_deref())?;
        match hours.parse::<f64>() {
            Ok(value) if value > 0.0 => return Ok(value),
            _ => eprintln!("Stunden müssen eine positive Zahl sein."),
        }
    }
}

#[derive(Clone)]
struct LookupAutocomplete(Vec<LookupItem>);

impl Autocomplete for LookupAutocomplete {
    fn get_suggestions(&mut self, input: &str) -> Result<Vec<String>, CustomUserError> {
        let input = input.to_lowercase();
        Ok(self
            .0
            .iter()
            .filter(|item| item.name.to_lowercase().contains(&input))
            .take(15)
            .map(ToString::to_string)
            .collect())
    }

    fn get_completion(
        &mut self,
        _input: &str,
        highlighted_suggestion: Option<String>,
    ) -> Result<Option<String>, CustomUserError> {
        Ok(highlighted_suggestion)
    }
}

fn prompt_lookup(label: &str, choices: Vec<LookupItem>) -> Result<String, String> {
    Text::new(label)
        .with_autocomplete(LookupAutocomplete(choices))
        .prompt()
        .map_err(|error| error.to_string())
}

#[derive(Clone)]
enum LocalProjectChoice {
    None,
    Project(Project),
}

impl std::fmt::Display for LocalProjectChoice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => formatter.write_str("Ohne Projekt"),
            Self::Project(project) => write!(formatter, "{} (#{})", project.name, project.id),
        }
    }
}

#[derive(Clone)]
enum LocalTaskChoice {
    None,
    Task(Task),
}

impl std::fmt::Display for LocalTaskChoice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => formatter.write_str("Ohne Task"),
            Self::Task(task) => write!(formatter, "{} (#{})", task.name, task.id),
        }
    }
}

fn selected_or_choose(
    query: String,
    initial: Vec<LookupItem>,
    results: Vec<LookupItem>,
) -> Result<Option<LookupItem>, String> {
    if query.is_empty() {
        return Ok(None);
    }
    if let Some(item) = initial.into_iter().find(|item| item.to_string() == query) {
        return Ok(Some(item));
    }
    if results.is_empty() {
        return Err(format!("Kein Treffer gefunden für '{query}'."));
    }
    // A single search hit is unambiguous, so skip the extra selection step.
    if results.len() == 1 {
        return Ok(results.into_iter().next());
    }
    Select::new("Treffer wählen:", results)
        .prompt()
        .map(Some)
        .map_err(|error| error.to_string())
}

async fn choose_project(
    paths: &AppPaths,
    config: &Value,
    lookup: &dyn ProjectTaskLookup,
) -> Result<Option<LookupItem>, String> {
    let initial = lookup.projects(paths, config, "").await?;
    let query = prompt_lookup("Projekt suchen (leer = kein Projekt):", initial.clone())?
        .trim()
        .to_owned();
    let results = if query.is_empty() || initial.iter().any(|item| item.to_string() == query) {
        Vec::new()
    } else {
        lookup.projects(paths, config, &query).await?
    };
    selected_or_choose(query, initial, results)
}

async fn choose_task(
    paths: &AppPaths,
    config: &Value,
    lookup: &dyn ProjectTaskLookup,
    project_id: Option<&str>,
) -> Result<Option<LookupItem>, String> {
    let initial = lookup.tasks(paths, config, project_id, "").await?;
    let query = prompt_lookup("Task suchen (leer = kein Task):", initial.clone())?
        .trim()
        .to_owned();
    let results = if query.is_empty() || initial.iter().any(|item| item.to_string() == query) {
        Vec::new()
    } else {
        lookup.tasks(paths, config, project_id, &query).await?
    };
    selected_or_choose(query, initial, results)
}

fn copy_template(template: TimeEntry) -> Result<TimeEntry, String> {
    // A template is normally reused for the current day, so the date defaults
    // to today while hours, project, task and description come from the entry.
    let work_date = prompt_date(Some(Local::now().date_naive().to_string()))?;
    let hours = prompt_hours(Some(template.hours))?;
    let description = prompt("Beschreibung:", template.description.as_deref())?;
    Ok(TimeEntry {
        id: 0,
        space_id: "default".into(),
        work_date,
        hours,
        description: Some(description),
        remote_id: None,
        remote_ids: Vec::new(),
        status: "new".into(),
        entry_status: None,
        error: None,
        ..template
    })
}

fn weekday_short(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Mon => "Mo",
        Weekday::Tue => "Di",
        Weekday::Wed => "Mi",
        Weekday::Thu => "Do",
        Weekday::Fri => "Fr",
        Weekday::Sat => "Sa",
        Weekday::Sun => "So",
    }
}

fn history_date(work_date: &str, today: NaiveDate) -> String {
    let Ok(date) = NaiveDate::parse_from_str(work_date, "%Y-%m-%d") else {
        return work_date.to_owned();
    };
    match (today - date).num_days() {
        0 => "Heute".to_owned(),
        1 => "Gestern".to_owned(),
        _ => format!(
            "{} {}",
            weekday_short(date.weekday()),
            date.format("%d.%m.")
        ),
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut truncated: String = text.chars().take(max.saturating_sub(1)).collect();
    truncated.push('…');
    truncated
}

/// Compact, aligned one-line label used by the history selection lists.
fn history_label(entry: &TimeEntry, today: NaiveDate) -> String {
    let mut context = entry
        .project_name
        .clone()
        .unwrap_or_else(|| "Ohne Projekt".to_owned());
    if let Some(task) = entry.task_name.as_deref().filter(|task| !task.is_empty()) {
        context.push_str(" › ");
        context.push_str(task);
    }
    format!(
        "#{:<3} {:<10} {:>4.1}h  {:<32} {}",
        entry.id,
        history_date(&entry.work_date, today),
        entry.hours,
        truncate(&context, 32),
        truncate(entry.description.as_deref().unwrap_or(""), 48),
    )
}

/// A history entry rendered with [`history_label`] so that both the visible
/// option and inquire's built-in filtering use the same text.
struct HistoryChoice(TimeEntry);

impl std::fmt::Display for HistoryChoice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&history_label(&self.0, Local::now().date_naive()))
    }
}

/// Selects a previous entry and creates a new, unsynchronised copy with only
/// date, hours and description changed by the user.
pub fn reuse_time_entry(entries: Vec<TimeEntry>) -> Result<TimeEntry, String> {
    if entries.is_empty() {
        return Err("Im Verlauf sind keine Einträge vorhanden.".into());
    }
    let choices = entries.into_iter().map(HistoryChoice).collect();
    let template = Select::new("Eintrag aus Verlauf wählen:", choices)
        .with_page_size(15)
        .with_help_message("Tippen zum Filtern · ↑/↓ wählen · Enter übernehmen")
        .prompt()
        .map_err(|error| error.to_string())?;
    copy_template(template.0)
}

enum AddMode {
    New,
    History(Box<TimeEntry>),
}

impl std::fmt::Display for AddMode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::New => write!(formatter, "Neuen Eintrag erfassen"),
            Self::History(entry) => {
                formatter.write_str(&history_label(entry, Local::now().date_naive()))
            }
        }
    }
}

/// Lets a bare `worklog add` start from either a blank form or a recent entry.
pub fn choose_add_mode(entries: Vec<TimeEntry>) -> Result<Option<TimeEntry>, String> {
    let choices = std::iter::once(AddMode::New)
        .chain(
            entries
                .into_iter()
                .map(|entry| AddMode::History(Box::new(entry))),
        )
        .collect();
    match Select::new("Was möchtest du erfassen?", choices)
        .with_page_size(15)
        .with_help_message("Tippen zum Filtern · ↑/↓ wählen · Enter übernehmen")
        .prompt()
        .map_err(|error| error.to_string())?
    {
        AddMode::New => Ok(None),
        AddMode::History(entry) => copy_template(*entry).map(Some),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProjectPickerSource {
    Local,
    Provider,
    None,
}

fn project_picker_source(config: &Value, has_local_projects: bool) -> ProjectPickerSource {
    let has_environment_url = !config["environmentUrl"]
        .as_str()
        .unwrap_or_default()
        .is_empty();
    if config["provider"].as_str() == Some("dataverse") && has_environment_url {
        ProjectPickerSource::Provider
    } else if has_local_projects {
        ProjectPickerSource::Local
    } else {
        ProjectPickerSource::None
    }
}

pub struct AddInput {
    pub interactive: bool,
    pub date: Option<String>,
    pub hours: Option<f64>,
    pub description: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub local_project_id: Option<i64>,
    pub task_id: Option<String>,
    pub local_task_id: Option<i64>,
    pub task_name: Option<String>,
}

/// Prompts only for values absent from `worklog add` flags when interactive mode is enabled.
pub async fn complete_time_entry(
    paths: &AppPaths,
    config: &Value,
    lookup: &dyn ProjectTaskLookup,
    local_projects: &dyn ProjectTaskRepository,
    input: AddInput,
) -> Result<TimeEntry, String> {
    let AddInput {
        interactive,
        date,
        hours,
        description,
        project_id,
        project_name,
        local_project_id,
        task_id,
        local_task_id,
        task_name,
    } = input;

    let mut local_project_picker_shown = false;
    let mut project_id = project_id;
    let mut project_name = project_name;
    let mut local_project_id = local_project_id;
    if interactive && project_id.is_none() && project_name.is_none() && local_project_id.is_none() {
        let projects = local_projects.list_projects()?;
        match project_picker_source(config, !projects.is_empty()) {
            ProjectPickerSource::Provider => {
                if let Some(project) = choose_project(paths, config, lookup).await? {
                    project_id = Some(project.id);
                    project_name = Some(project.name);
                }
            }
            ProjectPickerSource::Local => {
                local_project_picker_shown = true;
                let choices = std::iter::once(LocalProjectChoice::None)
                    .chain(projects.into_iter().map(LocalProjectChoice::Project))
                    .collect();
                if let LocalProjectChoice::Project(project) =
                    Select::new("Lokales Projekt wählen:", choices)
                        .prompt()
                        .map_err(|error| error.to_string())?
                {
                    local_project_id = Some(project.id);
                    project_name = Some(project.name);
                }
            }
            ProjectPickerSource::None => {}
        }
    }

    let mut task_id = task_id;
    let mut task_name = task_name;
    let mut local_task_id = local_task_id;
    if interactive && task_id.is_none() && task_name.is_none() && local_task_id.is_none() {
        if let Some(project_id) = local_project_id {
            let tasks = local_projects.list_tasks(Some(project_id))?;
            if !tasks.is_empty() {
                let choices = std::iter::once(LocalTaskChoice::None)
                    .chain(tasks.into_iter().map(LocalTaskChoice::Task))
                    .collect();
                if let LocalTaskChoice::Task(task) = Select::new("Lokalen Task wählen:", choices)
                    .prompt()
                    .map_err(|error| error.to_string())?
                {
                    local_task_id = Some(task.id);
                    task_name = Some(task.name);
                }
            }
        } else if !local_project_picker_shown
            && !config["environmentUrl"]
                .as_str()
                .unwrap_or_default()
                .is_empty()
            && let Some(task) = choose_task(paths, config, lookup, project_id.as_deref()).await?
        {
            task_id = Some(task.id);
            task_name = Some(task.name);
        }
    }

    let work_date = match date {
        Some(date) => dates::parse_date(&date)?.to_string(),
        None if interactive => prompt_date(Some(Local::now().date_naive().to_string()))?,
        None => Local::now().date_naive().to_string(),
    };
    let hours = match hours {
        Some(hours) if hours > 0.0 => hours,
        Some(_) => return Err("Stunden müssen eine positive Zahl sein.".into()),
        None if interactive => prompt_hours(Some(8.0))?,
        None => return Err("--hours angeben oder --interactive verwenden.".into()),
    };
    let description = match description {
        Some(description) => description,
        None if interactive => prompt("Beschreibung:", None)?,
        None => return Err("--description angeben oder --interactive verwenden.".into()),
    };

    Ok(TimeEntry {
        id: 0,
        space_id: "default".into(),
        work_date,
        project_id,
        project_name,
        local_project_id,
        task_id,
        task_name,
        local_task_id,
        hours,
        description: Some(description),
        remote_id: None,
        remote_ids: Vec::new(),
        status: "new".into(),
        entry_status: None,
        error: None,
    })
}

/// Interactively edits an existing entry. Date, hours and description are
/// prefilled with the current values; project and task are only touched after
/// an explicit confirmation so that editing works without Dataverse access.
pub async fn edit_time_entry(
    paths: &AppPaths,
    config: &Value,
    lookup: &dyn ProjectTaskLookup,
    local_projects: &dyn ProjectTaskRepository,
    entry: TimeEntry,
) -> Result<TimeEntry, String> {
    let work_date = prompt_date(Some(entry.work_date.clone()))?;
    let hours = prompt_hours(Some(entry.hours))?;
    let description = prompt("Beschreibung:", entry.description.as_deref())?;
    let change_lookups = Confirm::new("Projekt oder Task ändern?")
        .with_default(false)
        .prompt()
        .map_err(|error| error.to_string())?;
    let (project_id, project_name, local_project_id, task_id, task_name, local_task_id) =
        if change_lookups {
            let projects = local_projects.list_projects()?;
            if !projects.is_empty() {
                let choices = std::iter::once(LocalProjectChoice::None)
                    .chain(projects.into_iter().map(LocalProjectChoice::Project))
                    .collect();
                match Select::new("Lokales Projekt wählen:", choices)
                    .prompt()
                    .map_err(|error| error.to_string())?
                {
                    LocalProjectChoice::None => (None, None, None, None, None, None),
                    LocalProjectChoice::Project(project) => {
                        let tasks = local_projects.list_tasks(Some(project.id))?;
                        let task = if tasks.is_empty() {
                            None
                        } else {
                            let choices = std::iter::once(LocalTaskChoice::None)
                                .chain(tasks.into_iter().map(LocalTaskChoice::Task))
                                .collect();
                            match Select::new("Lokalen Task wählen:", choices)
                                .prompt()
                                .map_err(|error| error.to_string())?
                            {
                                LocalTaskChoice::None => None,
                                LocalTaskChoice::Task(task) => Some(task),
                            }
                        };
                        (
                            project.dataverse_id,
                            Some(project.name),
                            Some(project.id),
                            task.as_ref().and_then(|task| task.dataverse_id.clone()),
                            task.as_ref().map(|task| task.name.clone()),
                            task.map(|task| task.id),
                        )
                    }
                }
            } else if !config["environmentUrl"]
                .as_str()
                .unwrap_or_default()
                .is_empty()
            {
                let project = choose_project(paths, config, lookup).await?;
                let project_id = project.as_ref().map(|item| item.id.clone());
                let project_name = project.as_ref().map(|item| item.name.clone());
                let task = choose_task(paths, config, lookup, project_id.as_deref()).await?;
                (
                    project_id,
                    project_name,
                    None,
                    task.as_ref().map(|item| item.id.clone()),
                    task.as_ref().map(|item| item.name.clone()),
                    None,
                )
            } else {
                (None, None, None, None, None, None)
            }
        } else {
            (
                entry.project_id,
                entry.project_name,
                entry.local_project_id,
                entry.task_id,
                entry.task_name,
                entry.local_task_id,
            )
        };
    Ok(TimeEntry {
        id: entry.id,
        space_id: entry.space_id,
        work_date,
        project_id,
        project_name,
        local_project_id,
        task_id,
        task_name,
        local_task_id,
        hours,
        description: Some(description),
        remote_id: entry.remote_id,
        remote_ids: entry.remote_ids,
        status: entry.status,
        entry_status: entry.entry_status,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(work_date: &str, description: &str) -> TimeEntry {
        TimeEntry {
            id: 7,
            space_id: "default".into(),
            work_date: work_date.into(),
            local_project_id: None,
            local_task_id: None,
            project_id: None,
            project_name: Some("Projekt A".into()),
            task_id: None,
            task_name: Some("Task A".into()),
            hours: 7.5,
            description: Some(description.into()),
            remote_id: None,
            remote_ids: Vec::new(),
            status: "new".into(),
            entry_status: None,
            error: None,
        }
    }

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 9, 3).unwrap()
    }

    #[test]
    fn dataverse_picker_uses_provider_lookup_even_with_local_projects() {
        let config = serde_json::json!({
            "provider": "dataverse",
            "environmentUrl": "https://example.crm.dynamics.com"
        });
        assert_eq!(
            project_picker_source(&config, true),
            ProjectPickerSource::Provider
        );
    }

    #[test]
    fn local_picker_uses_local_projects() {
        let config = serde_json::json!({"provider": "local"});
        assert_eq!(
            project_picker_source(&config, true),
            ProjectPickerSource::Local
        );
    }

    #[test]
    fn dataverse_without_environment_url_falls_back_to_local_projects() {
        let config = serde_json::json!({"provider": "dataverse"});
        assert_eq!(
            project_picker_source(&config, true),
            ProjectPickerSource::Local
        );
    }

    #[test]
    fn history_label_uses_relative_dates_and_alignment() {
        let label = history_label(&entry("2026-09-03", "Review"), today());
        assert!(label.starts_with("#7   Heute"), "{label}");
        assert!(label.contains("7.5h"));
        assert!(label.contains("Projekt A › Task A"));
        assert!(label.ends_with("Review"));

        let older = history_label(&entry("2026-08-31", "Review"), today());
        assert!(older.contains("Mo 31.08."), "{older}");
    }

    #[test]
    fn history_label_truncates_long_descriptions() {
        let label = history_label(&entry("2026-09-03", &"x".repeat(80)), today());
        assert!(label.ends_with('…'));
    }
}
