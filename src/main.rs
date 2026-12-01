use chrono::{Datelike, Duration, NaiveDate};
use clap::{Parser, Subcommand};
use comfy_table::{ColumnConstraint, ContentArrangement, Table, presets::UTF8_FULL};
use worklog::{
    bootstrap,
    commands::{
        AppMediator,
        auth::{Login, Logout},
        config::{GetConfig, SetConfig, ShowConfig},
        discover::{
            DiscoverBindname, DiscoverEntity, DiscoverFind, DiscoverMyProjects, DiscoverMyresource,
        },
        doctor::Doctor,
        projects::{
            CreateProject, CreateTask, DeleteProject, DeleteTask, ListProjects, ListTasks,
            UpdateProject, UpdateTask,
        },
        pull::PullTimeEntries,
        spaces::{CreateSpace, CurrentSpace, ListSpaces, UseSpace},
        sync::SyncTimeEntries,
        time_entries::{
            CreateTimeEntry, GetTimeEntry, ListTimeEntries, RemoveTimeEntry, RestoreTimeEntry,
            UpdateTimeEntry,
        },
    },
    config, dates, interactive,
    model::TimeEntry,
    paths::AppPaths,
};

#[derive(Parser)]
#[command(
    name = "worklog",
    version,
    arg_required_else_help = true,
    about = "Worklog: Lokale Spaces, Projekte, Tasks und Zeiteinträge verwalten; optional mit Dataverse synchronisieren."
)]
struct Cli {
    /// Use a specific space for this invocation.
    #[arg(long, global = true)]
    space: Option<String>,
    /// Persistently select the active space.
    #[arg(long, global = true, value_name = "ID")]
    use_space: Option<String>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Beim konfigurierten Provider anmelden.
    Login {
        /// Device-Code-Flow statt Browser-Login verwenden.
        #[arg(long)]
        device_code: bool,
        /// Browser für den Login öffnen (z. B. edge; Standard: System-Browser).
        #[arg(
            long,
            value_parser = ["edge", "chrome", "firefox", "safari"],
            conflicts_with = "device_code"
        )]
        web: Option<String>,
    },
    /// Die gespeicherte Anmeldung verwerfen.
    Logout,
    /// Konfiguration anzeigen und ändern.
    Config {
        #[command(subcommand)]
        command: Config,
    },
    /// Einen Zeiteintrag erfassen.
    Add {
        /// Fehlende Werte abfragen sowie Projekt und Task suchen.
        #[arg(long)]
        interactive: bool,
        /// Datum des Eintrags (YYYY-MM-DD, 01.09., gestern, Montag, +2).
        #[arg(long)]
        date: Option<String>,
        /// Gearbeitete Stunden.
        #[arg(long)]
        hours: Option<f64>,
        /// Beschreibung des Eintrags.
        #[arg(long)]
        description: Option<String>,
        /// Lokale Projekt-ID aus `worklog project list`.
        #[arg(long, conflicts_with_all = ["project_id", "project_name"])]
        project: Option<i64>,
        /// Dataverse-ID des Projekts (Legacy-Direktzuordnung).
        #[arg(long)]
        project_id: Option<String>,
        /// Projektname ohne Dataverse-Zugriff.
        #[arg(long)]
        project_name: Option<String>,
        /// Lokale Task-ID aus `worklog task list`.
        #[arg(long, conflicts_with_all = ["task_id", "task_name"])]
        task: Option<i64>,
        /// Dataverse-ID des Tasks (Legacy-Direktzuordnung).
        #[arg(long)]
        task_id: Option<String>,
        /// Taskname ohne Dataverse-Zugriff.
        #[arg(long)]
        task_name: Option<String>,
    },
    /// Einen bestehenden Eintrag interaktiv bearbeiten.
    Edit {
        /// ID des Eintrags (siehe `worklog list`).
        id: i64,
    },
    /// Einen Eintrag löschen (lokal oder in Dataverse) oder wiederherstellen.
    Remove {
        /// ID des Eintrags (siehe `worklog list`).
        id: i64,
        /// Gelöschten Eintrag wiederherstellen statt löschen.
        #[arg(long)]
        undo: bool,
    },
    /// Alle Einträge einer Woche anzeigen.
    Week {
        /// Beliebiger Tag der Woche (Standard: heute).
        date: Option<String>,
        /// Übersicht als JSON ausgeben.
        #[arg(long, conflicts_with = "calendar")]
        json: bool,
        /// Einträge als Kalender mit gestapelten Tages-Spalten anzeigen.
        #[arg(long, conflicts_with = "json")]
        calendar: bool,
    },
    /// Alle lokalen Einträge tabellarisch anzeigen.
    List,
    /// Einen der letzten Einträge als Vorlage für einen neuen Eintrag verwenden.
    History {
        /// Anzahl der angebotenen Vorlagen.
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Einträge aus Dataverse abrufen.
    Pull {
        /// Einzelner Tag (Standard: aktuelle Woche).
        date: Option<String>,
        /// Startdatum des Zeitraums.
        #[arg(long = "from", value_name = "FROM")]
        from: Option<String>,
        /// Enddatum des Zeitraums.
        #[arg(long, value_name = "TO")]
        to: Option<String>,
    },
    /// Lokale Änderungen nach Dataverse übertragen.
    Sync {
        /// Nur anzeigen, was übertragen würde.
        #[arg(long)]
        dry_run: bool,
    },
    /// Konfiguration, Anmeldung und Datenbank prüfen.
    Doctor,
    /// Lokale Projekte verwalten.
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Lokale Tasks verwalten.
    Task {
        #[command(subcommand)]
        command: TaskCommand,
    },
    /// Workspaces verwalten.
    Space {
        #[command(subcommand)]
        command: Space,
    },
    /// Metadaten des konfigurierten Providers untersuchen.
    Discover {
        #[command(subcommand)]
        command: Discover,
    },
}

#[derive(Subcommand)]
enum ProjectCommand {
    /// Projekt lokal anlegen.
    Create {
        name: String,
        #[arg(long)]
        dataverse_id: Option<String>,
    },
    /// Lokale Projekte anzeigen.
    List,
    /// Name oder Dataverse-Verknüpfung ändern.
    Update {
        id: i64,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        dataverse_id: Option<String>,
        #[arg(long, conflicts_with = "dataverse_id")]
        clear_dataverse_id: bool,
    },
    /// Projekt löschen, sofern es keine Tasks oder Einträge referenzieren.
    Delete { id: i64 },
}

#[derive(Subcommand)]
enum TaskCommand {
    /// Task lokal anlegen.
    Create {
        #[arg(long)]
        project: i64,
        name: String,
        #[arg(long)]
        dataverse_id: Option<String>,
    },
    /// Lokale Tasks anzeigen.
    List {
        #[arg(long)]
        project: Option<i64>,
    },
    /// Name oder Dataverse-Verknüpfung ändern.
    Update {
        id: i64,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        dataverse_id: Option<String>,
        #[arg(long, conflicts_with = "dataverse_id")]
        clear_dataverse_id: bool,
    },
    /// Task löschen, sofern kein Eintrag darauf verweist.
    Delete { id: i64 },
}

#[derive(Subcommand)]
enum Space {
    /// Workspaces anzeigen.
    List,
    /// Aktiven Workspace anzeigen.
    Current,
    /// Workspace erstellen.
    Create { id: String, name: String },
    /// Aktiven Workspace dauerhaft wechseln.
    Use { id: String },
}

#[derive(Subcommand)]
enum Config {
    /// Gesamte Konfiguration ausgeben.
    Show,
    /// Einzelnen Konfigurationswert ausgeben.
    Get {
        /// Punktgetrennter Schlüssel, z. B. `mapping.timezone`.
        key: String,
    },
    /// Einen Konfigurationswert setzen.
    Set {
        /// Punktgetrennter Schlüssel, z. B. `environmentUrl`.
        key: String,
        /// Neuer Wert.
        value: String,
    },
}

#[derive(Subcommand)]
enum Discover {
    /// Metadaten einer Entität anzeigen.
    Entity {
        /// Logischer Name, z. B. `msdyn_timeentry`.
        logical_name: String,
    },
    /// Entitäten nach Text durchsuchen.
    Find {
        /// Suchtext für den logischen Namen.
        text: String,
    },
    /// Die eigene Bookable-Resource-ID ermitteln.
    Myresource,
    /// Eigene Projekte auflisten.
    Myprojects,
    /// Bindenamen eines Lookup-Attributs ermitteln.
    Bindname {
        entity_logical_name: String,
        attribute_logical_name: String,
    },
}

fn status_label(entry: &TimeEntry) -> String {
    let base = match entry.status.as_str() {
        "new" => "offen",
        "modified" => "geändert",
        "deleted" => "gelöscht",
        "synced" => "synchronisiert",
        other => other,
    };
    match entry
        .entry_status
        .as_deref()
        .filter(|status| !status.is_empty())
    {
        Some(status) => format!("{base} · {status}"),
        None => base.to_owned(),
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let mut shortened: String = text.chars().take(max.saturating_sub(1)).collect();
        shortened.push('…');
        shortened
    }
}

fn entries_table(entries: &[TimeEntry]) -> Table {
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        // Fits the table to the terminal width when running in a tty;
        // falls back to the full content width when piped.
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            "ID", "Datum", "Std.", "Projekt", "Task", "Text", "Status", "Fehler",
        ]);
    for entry in entries {
        table.add_row(vec![
            format!("#{}", entry.id),
            entry.work_date.clone(),
            format!("{}h", entry.hours),
            entry.project_name.clone().unwrap_or_default(),
            entry.task_name.clone().unwrap_or_default(),
            entry.description.clone().unwrap_or_default(),
            status_label(entry),
            truncate(entry.error.as_deref().unwrap_or(""), 40),
        ]);
    }
    // Keep the compact columns on a single line; project, task and text may
    // shrink and wrap so the table still fits narrow terminals.
    for index in [0, 1, 2] {
        if let Some(column) = table.column_mut(index) {
            column.set_constraint(ColumnConstraint::ContentWidth);
        }
    }
    table
}

fn format_hours(hours: f64) -> String {
    if hours == 0.0 {
        "0".to_owned()
    } else {
        hours.to_string()
    }
}

fn weekday_short(date: NaiveDate) -> &'static str {
    match date.weekday() {
        chrono::Weekday::Mon => "Mo",
        chrono::Weekday::Tue => "Di",
        chrono::Weekday::Wed => "Mi",
        chrono::Weekday::Thu => "Do",
        chrono::Weekday::Fri => "Fr",
        chrono::Weekday::Sat => "Sa",
        chrono::Weekday::Sun => "So",
    }
}

fn calendar_cell(date: NaiveDate, entries: &[TimeEntry]) -> String {
    let date_string = date.to_string();
    let day_entries: Vec<_> = entries
        .iter()
        .filter(|entry| entry.work_date == date_string)
        .collect();
    let mut lines = vec![format!("{} {}", weekday_short(date), date.format("%d.%m."))];

    if day_entries.is_empty() {
        lines.push("Keine Einträge".to_owned());
    } else {
        for entry in &day_entries {
            lines.push(format!("#{} · {}h", entry.id, format_hours(entry.hours)));
            let project = entry
                .project_name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or("Ohne Projekt");
            let detail = entry
                .task_name
                .as_deref()
                .filter(|name| !name.is_empty())
                .or_else(|| entry.description.as_deref().filter(|text| !text.is_empty()));
            lines.push(match detail {
                Some(detail) => format!("{project} / {detail}"),
                None => project.to_owned(),
            });
        }
    }

    let day_total: f64 = day_entries.iter().map(|entry| entry.hours).sum();
    lines.push(format!("Tagessumme: {}h", format_hours(day_total)));
    lines.join("\n")
}

fn calendar_table(entries: &[TimeEntry], from: &str) -> Result<Table, String> {
    let start = NaiveDate::parse_from_str(from, "%Y-%m-%d")
        .map_err(|error| format!("Ungültiges Wochenstartdatum {from}: {error}"))?;
    let terminal_width = crossterm::terminal::size()
        .map(|(width, _)| usize::from(width))
        .unwrap_or(80);
    let columns = (terminal_width.saturating_sub(1) / 28).clamp(1, 7);

    let days: Vec<_> = (0..7)
        .map(|offset| start + Duration::days(offset))
        .collect();
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic);

    for week_row in days.chunks(columns) {
        let mut cells: Vec<String> = week_row
            .iter()
            .map(|date| calendar_cell(*date, entries))
            .collect();
        cells.resize(columns, String::new());
        table.add_row(cells);
    }

    Ok(table)
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    if let Err(error) = run(cli).await {
        eprintln!("{error}");
        std::process::exit(1)
    }
}

async fn run(cli: Cli) -> Result<(), String> {
    let use_space = cli.use_space;
    let command = cli.command;
    if use_space.is_some() && command.is_some() {
        return Err("--use-space cannot be combined with a command.".into());
    }
    let paths = AppPaths::discover().map_err(|error| error.to_string())?;
    let mut config = config::load(&paths).map_err(|error| error.to_string())?;
    if let Some(space) = cli.space {
        config::ensure_space(&mut config, &space).map_err(|error| error.to_string())?;
        config::set_value(&mut config, "activeSpace", space).map_err(|error| error.to_string())?;
    }
    let context = bootstrap::build_context(paths.clone(), config.clone())?;
    let config = context.config.clone();
    let paths = context.paths.clone();
    let project_lookup = context.project_lookup.clone();
    let project_tasks = context.project_tasks.clone();
    let mediator = AppMediator::new(context);
    if let Some(id) = use_space {
        println!("{}", mediator.send(UseSpace { id }).await?);
        return Ok(());
    }
    let command = command.ok_or_else(|| "A command or --use-space is required.".to_owned())?;

    match command {
        Command::Config {
            command: Config::Show,
        } => println!("{}", mediator.send(ShowConfig).await?),
        Command::Project { command } => match command {
            ProjectCommand::Create { name, dataverse_id } => println!(
                "{}",
                mediator.send(CreateProject { name, dataverse_id }).await?
            ),
            ProjectCommand::List => println!("{}", mediator.send(ListProjects).await?),
            ProjectCommand::Update {
                id,
                name,
                dataverse_id,
                clear_dataverse_id,
            } => println!(
                "{}",
                mediator
                    .send(UpdateProject {
                        id,
                        name,
                        dataverse_id,
                        clear_dataverse_id
                    })
                    .await?
            ),
            ProjectCommand::Delete { id } => {
                println!("{}", mediator.send(DeleteProject { id }).await?)
            }
        },
        Command::Task { command } => match command {
            TaskCommand::Create {
                project,
                name,
                dataverse_id,
            } => println!(
                "{}",
                mediator
                    .send(CreateTask {
                        project_id: project,
                        name,
                        dataverse_id
                    })
                    .await?
            ),
            TaskCommand::List { project } => println!(
                "{}",
                mediator
                    .send(ListTasks {
                        project_id: project
                    })
                    .await?
            ),
            TaskCommand::Update {
                id,
                name,
                dataverse_id,
                clear_dataverse_id,
            } => println!(
                "{}",
                mediator
                    .send(UpdateTask {
                        id,
                        name,
                        dataverse_id,
                        clear_dataverse_id
                    })
                    .await?
            ),
            TaskCommand::Delete { id } => println!("{}", mediator.send(DeleteTask { id }).await?),
        },
        Command::Space {
            command: Space::List,
        } => println!("{}", mediator.send(ListSpaces).await?),
        Command::Space {
            command: Space::Current,
        } => println!("{}", mediator.send(CurrentSpace).await?),
        Command::Space {
            command: Space::Create { id, name },
        } => println!("{}", mediator.send(CreateSpace { id, name }).await?),
        Command::Space {
            command: Space::Use { id },
        } => println!("{}", mediator.send(UseSpace { id }).await?),
        Command::Config {
            command: Config::Get { key },
        } => println!("{}", mediator.send(GetConfig { key }).await?),
        Command::Config {
            command: Config::Set { key, value },
        } => println!("{}", mediator.send(SetConfig { key, value }).await?),
        Command::Logout => println!("{}", mediator.send(Logout).await?),
        Command::Login { device_code, web } => {
            println!("{}", mediator.send(Login { device_code, web }).await?)
        }
        Command::List => {
            let entries = mediator
                .send(ListTimeEntries {
                    from: None,
                    to: None,
                    include_deleted: true,
                })
                .await?;
            if entries.is_empty() {
                println!("Keine Einträge vorhanden.");
            } else {
                println!("{}", entries_table(&entries));
            }
        }
        Command::History { limit } => {
            let entries = mediator
                .send(ListTimeEntries {
                    from: None,
                    to: None,
                    include_deleted: false,
                })
                .await?;
            let templates = entries.into_iter().take(limit).collect();
            let entry = interactive::reuse_time_entry(templates)?;
            let id = mediator.send(CreateTimeEntry { entry }).await?;
            println!("Eintrag #{id} aus Verlauf erfasst.")
        }
        Command::Week {
            date,
            json,
            calendar,
        } => {
            let (from, to) = dates::week(date.as_deref())?;
            let entries = mediator
                .send(ListTimeEntries {
                    from: Some(from.clone()),
                    to: Some(to.clone()),
                    include_deleted: false,
                })
                .await?;
            let total: f64 = entries.iter().map(|entry| entry.hours).sum();
            if json {
                let output = serde_json::json!({
                    "from": from,
                    "to": to,
                    "entries": entries.iter().map(|entry| serde_json::json!({
                        "id": entry.id,
                        "work_date": entry.work_date,
                        "project_id": entry.project_id,
                        "project_name": entry.project_name,
                        "local_project_id": entry.local_project_id,
                        "task_id": entry.task_id,
                        "task_name": entry.task_name,
                        "local_task_id": entry.local_task_id,
                        "hours": entry.hours,
                        "description": entry.description,
                        "remote_id": entry.remote_id,
                        "remote_ids": entry.remote_ids.iter().map(|remote| serde_json::json!({
                            "provider": remote.provider.as_str(),
                            "id": remote.value,
                        })).collect::<Vec<_>>(),
                        "status": entry.status,
                        "entry_status": entry.entry_status,
                        "error": entry.error,
                    })).collect::<Vec<_>>(),
                    "total_hours": total,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&output).map_err(|error| error.to_string())?
                );
            } else if calendar {
                println!("Woche {from} – {to}");
                println!("{}", calendar_table(&entries, &from)?);
                println!("Summe: {}h", format_hours(total));
            } else {
                println!("Woche {from} – {to}");
                if entries.is_empty() {
                    println!("  Keine Einträge.");
                } else {
                    println!("{}", entries_table(&entries));
                }
                println!("  Summe: {total}h")
            }
        }
        Command::Remove { id, undo } => {
            if undo {
                mediator.send(RestoreTimeEntry { id }).await?;
                println!("Eintrag #{id} wiederhergestellt.")
            } else {
                mediator.send(RemoveTimeEntry { id }).await?;
                println!("Eintrag #{id} zum Löschen vorgemerkt.")
            }
        }
        Command::Add {
            interactive: force_interactive,
            date,
            hours,
            description,
            project,
            project_id,
            project_name,
            task,
            task_id,
            task_name,
        } => {
            let choose_history = date.is_none()
                && hours.is_none()
                && description.is_none()
                && project.is_none()
                && project_id.is_none()
                && project_name.is_none()
                && task.is_none()
                && task_id.is_none()
                && task_name.is_none();
            if choose_history {
                let entries = mediator
                    .send(ListTimeEntries {
                        from: None,
                        to: None,
                        include_deleted: false,
                    })
                    .await?;
                if let Some(entry) =
                    interactive::choose_add_mode(entries.into_iter().take(10).collect())?
                {
                    let id = mediator.send(CreateTimeEntry { entry }).await?;
                    println!("Eintrag #{id} aus Verlauf erfasst.");
                    return Ok(());
                }
            }
            let interactive = force_interactive || hours.is_none() || description.is_none();
            let entry = interactive::complete_time_entry(
                &paths,
                &config,
                project_lookup.as_ref(),
                project_tasks.as_ref(),
                interactive::AddInput {
                    interactive,
                    date,
                    hours,
                    description,
                    project_id,
                    project_name,
                    local_project_id: project,
                    task_id,
                    local_task_id: task,
                    task_name,
                },
            )
            .await?;
            let id = mediator.send(CreateTimeEntry { entry }).await?;
            println!("Eintrag #{id} erfasst.")
        }
        Command::Edit { id } => {
            let entry = mediator.send(GetTimeEntry { id }).await?;
            let entry = interactive::edit_time_entry(
                &paths,
                &config,
                project_lookup.as_ref(),
                project_tasks.as_ref(),
                entry,
            )
            .await?;
            mediator.send(UpdateTimeEntry { id, entry }).await?;
            println!("Eintrag #{id} aktualisiert.");
        }
        Command::Pull { date, from, to } => {
            let summary = mediator.send(PullTimeEntries { from, to, date }).await?;
            println!(
                "Pull fertig ({} – {}): {} neu, {} aktualisiert.",
                summary.from, summary.to, summary.created, summary.updated
            );
        }
        Command::Sync { dry_run } => {
            let summary = mediator.send(SyncTimeEntries { dry_run }).await?;
            if summary.is_empty() {
                println!("Nichts zu synchronisieren – alles aktuell.");
            } else {
                for outcome in &summary.outcomes {
                    if summary.dry_run {
                        println!("[dry-run] {} {}", outcome.action, outcome.label);
                    } else if outcome.ok {
                        println!("✓ Synchronisiert: {}", outcome.label);
                    } else {
                        eprintln!(
                            "✘ Fehler bei {}: {}",
                            outcome.label,
                            outcome.error.as_deref().unwrap_or("")
                        );
                    }
                }
                println!("{}", summary.message());
            }
        }
        Command::Doctor => {
            let report = mediator.send(Doctor).await?;
            for check in &report.checks {
                let suffix = if check.ok || check.hint.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", check.hint)
                };
                println!(
                    "{} {}{suffix}",
                    if check.ok { "✓" } else { "✘" },
                    check.label
                );
            }
            if report.healthy {
                println!("Alles in Ordnung.");
            } else {
                return Err("Einige Prüfungen sind fehlgeschlagen – siehe Ausgabe oben.".into());
            }
        }
        Command::Discover { command } => {
            let output = match command {
                Discover::Myprojects => mediator.send(DiscoverMyProjects).await?,
                Discover::Entity { logical_name } => {
                    mediator.send(DiscoverEntity { logical_name }).await?
                }
                Discover::Find { text } => mediator.send(DiscoverFind { text }).await?,
                Discover::Myresource => mediator.send(DiscoverMyresource).await?,
                Discover::Bindname {
                    entity_logical_name,
                    attribute_logical_name,
                } => {
                    mediator
                        .send(DiscoverBindname {
                            entity_logical_name,
                            attribute_logical_name,
                        })
                        .await?
                }
            };
            println!("{output}");
        }
    }

    Ok(())
}
