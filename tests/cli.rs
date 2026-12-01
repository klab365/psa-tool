use std::process::{Command, Output};
use tempfile::TempDir;
use worklog::paths::AppPaths;

fn psa(home: &TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_worklog"))
        .args(args)
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .output()
        .expect("Worklog CLI starts")
}

fn stdout(output: Output) -> String {
    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("UTF-8 output")
}

#[test]
fn local_entry_workflow_uses_shared_home_directory() {
    let home = tempfile::tempdir().expect("temporary HOME");

    let output = psa(
        &home,
        &[
            "config",
            "set",
            "environmentUrl",
            "https://example.crm4.dynamics.com",
        ],
    );
    assert!(stdout(output).contains("environmentUrl = https://example.crm4.dynamics.com"));

    let output = psa(
        &home,
        &[
            "add",
            "--date",
            "2026-09-01",
            "--hours",
            "7.5",
            "--description",
            "Integrationstest",
            "--project-name",
            "Projekt A",
            "--task-name",
            "Task A",
        ],
    );
    assert!(stdout(output).contains("Eintrag #1 erfasst."));

    let output = psa(&home, &["list"]);
    let output = stdout(output);
    assert!(output.contains("#1"));
    assert!(output.contains("2026-09-01"));
    assert!(output.contains("7.5h"));
    assert!(output.contains("Projekt A"));
    assert!(output.contains("Task A"));
    assert!(output.contains("offen"));

    let output = psa(&home, &["week", "2026-09-01"]);
    let output = stdout(output);
    assert!(output.contains("Woche 2026-08-31 – 2026-09-06"));
    assert!(output.contains("Summe: 7.5h"));

    let calendar_output = stdout(psa(&home, &["week", "2026-09-01", "--calendar"]));
    assert!(calendar_output.contains("Woche 2026-08-31 – 2026-09-06"));
    assert!(calendar_output.contains("Mo"));
    assert!(calendar_output.contains("Di"));
    assert!(calendar_output.contains("#1"));
    assert!(calendar_output.contains("Projekt A"));
    assert!(calendar_output.contains("Task A"));
    assert!(calendar_output.contains("Tagessumme: 7.5h"));
    assert!(calendar_output.contains("Tagessumme: 0h"));
    assert!(!calendar_output.contains("-0h"));
    assert!(calendar_output.contains("Keine Einträge"));

    let incompatible_options = psa(&home, &["week", "2026-09-01", "--calendar", "--json"]);
    assert!(!incompatible_options.status.success());

    let json_output = stdout(psa(&home, &["week", "2026-09-01", "--json"]));
    let overview: serde_json::Value =
        serde_json::from_str(&json_output).expect("week JSON is valid");
    assert_eq!(overview["from"], "2026-08-31");
    assert_eq!(overview["to"], "2026-09-06");
    assert_eq!(overview["total_hours"], 7.5);
    assert_eq!(overview["entries"].as_array().unwrap().len(), 1);
    assert_eq!(overview["entries"][0]["work_date"], "2026-09-01");
    assert_eq!(overview["entries"][0]["project_name"], "Projekt A");

    // No credentials are configured: this proves dry-run does not contact
    // Dataverse and does not modify the pending entry.
    let sync_output = stdout(psa(&home, &["sync", "--dry-run"]));
    assert!(sync_output.contains("[dry-run] CREATE 2026-09-01 | Projekt A | 7.5h"));
    assert!(sync_output.contains("Dry-run fertig: 1 erstellen"));
    assert!(stdout(psa(&home, &["list"])).contains("offen"));

    let output = psa(&home, &["remove", "1"]);
    assert!(stdout(output).contains("Eintrag #1 zum Löschen vorgemerkt."));
    assert!(!stdout(psa(&home, &["list"])).contains("#1 "));
}

#[test]
fn spaces_isolate_entries_and_provider_configuration() {
    let home = tempfile::tempdir().expect("temporary HOME");
    assert!(stdout(psa(&home, &["space", "create", "klab", "Klab"])).contains("Created space"));

    stdout(psa(
        &home,
        &[
            "add",
            "--date",
            "2026-09-01",
            "--hours",
            "1",
            "--description",
            "Konplan",
        ],
    ));
    stdout(psa(
        &home,
        &[
            "--space",
            "klab",
            "add",
            "--date",
            "2026-09-02",
            "--hours",
            "2",
            "--description",
            "Klab",
        ],
    ));

    let default_entries = stdout(psa(&home, &["--space", "default", "list"]));
    assert!(default_entries.contains("Konplan"));
    assert!(!default_entries.contains("Klab"));
    let klab_entries = stdout(psa(&home, &["--space", "klab", "list"]));
    assert!(klab_entries.contains("Klab"));
    assert!(!klab_entries.contains("Konplan"));

    stdout(psa(
        &home,
        &["--space", "klab", "config", "set", "provider", "dataverse"],
    ));
    stdout(psa(
        &home,
        &[
            "--space",
            "klab",
            "config",
            "set",
            "environmentUrl",
            "https://klab.crm.dynamics.com",
        ],
    ));
    let config: serde_json::Value = serde_json::from_slice(
        &std::fs::read(AppPaths::for_home(home.path().to_path_buf()).config_file)
            .expect("config is saved"),
    )
    .expect("config is valid JSON");
    assert_eq!(config["spaces"]["klab"]["provider"], "dataverse");
    assert_eq!(
        config["spaces"]["klab"]["options"]["clientId"],
        "51f81489-12ee-4a9e-aaae-a2591f45987d"
    );
    assert_eq!(
        config["spaces"]["klab"]["options"]["mapping"]["timeEntryEntitySet"],
        "msdyn_timeentries"
    );
    assert_eq!(
        stdout(psa(
            &home,
            &["--space", "klab", "config", "get", "provider"]
        ))
        .trim(),
        "dataverse"
    );
    assert_eq!(
        config["spaces"]["klab"]["options"]["environmentUrl"],
        "https://klab.crm.dynamics.com"
    );
    assert!(config.get("environmentUrl").is_none());

    stdout(psa(
        &home,
        &["--space", "klab", "config", "set", "provider", "local"],
    ));
    let config: serde_json::Value = serde_json::from_slice(
        &std::fs::read(AppPaths::for_home(home.path().to_path_buf()).config_file)
            .expect("updated config is saved"),
    )
    .expect("updated config is valid JSON");
    assert_eq!(config["spaces"]["klab"]["provider"], "local");
    assert_eq!(config["spaces"]["klab"]["options"], serde_json::json!({}));

    stdout(psa(&home, &["--use-space", "klab"]));
    assert!(stdout(psa(&home, &["space", "current"])).contains("Klab (klab)"));
    assert!(
        !psa(
            &home,
            &["--space", "klab", "config", "set", "provider", "other"]
        )
        .status
        .success()
    );
}

#[test]
fn local_projects_and_tasks_are_space_scoped_and_resolve_for_entries() {
    let home = tempfile::tempdir().expect("temporary HOME");
    let project = stdout(psa(
        &home,
        &[
            "project",
            "create",
            "Freelance",
            "--dataverse-id",
            "remote-project-1",
        ],
    ));
    assert!(project.contains("Project #1"));
    let task = stdout(psa(
        &home,
        &[
            "task",
            "create",
            "--project",
            "1",
            "Design",
            "--dataverse-id",
            "remote-task-1",
        ],
    ));
    assert!(task.contains("Task #1"));

    stdout(psa(
        &home,
        &[
            "add",
            "--date",
            "2026-09-01",
            "--hours",
            "2",
            "--description",
            "Local",
            "--project",
            "1",
            "--task",
            "1",
        ],
    ));
    let entries = stdout(psa(&home, &["list"]));
    assert!(entries.contains("Freelance"));
    assert!(entries.contains("Design"));

    let local_projects = stdout(psa(&home, &["project", "list"]));
    assert!(local_projects.contains("Freelance"));
    let local_tasks = stdout(psa(&home, &["task", "list", "--project", "1"]));
    assert!(local_tasks.contains("Design"));
    assert!(local_tasks.contains("remote-task-1"));
    let week_json = stdout(psa(&home, &["week", "2026-09-01", "--json"]));
    let entries: serde_json::Value = serde_json::from_str(&week_json).expect("week JSON is valid");
    assert_eq!(entries["entries"][0]["project_id"], "remote-project-1");
    assert_eq!(entries["entries"][0]["task_id"], "remote-task-1");
    assert_eq!(entries["entries"][0]["local_project_id"], 1);
    assert_eq!(entries["entries"][0]["local_task_id"], 1);
    assert!(!psa(&home, &["project", "delete", "1"]).status.success());
    assert!(!psa(&home, &["task", "delete", "1"]).status.success());

    stdout(psa(
        &home,
        &["project", "update", "1", "--name", "Freelance 2"],
    ));
    assert!(stdout(psa(&home, &["project", "list"])).contains("Freelance 2"));
    let removable = stdout(psa(&home, &["project", "create", "Temporary"]));
    assert!(removable.contains("Project #2"));
    let removable_task = stdout(psa(
        &home,
        &["task", "create", "--project", "2", "Temporary task"],
    ));
    assert!(removable_task.contains("Task #2"));
    stdout(psa(&home, &["task", "delete", "2"]));
    stdout(psa(&home, &["project", "delete", "2"]));

    stdout(psa(&home, &["space", "create", "klab", "Klab"]));
    assert!(!stdout(psa(&home, &["--space", "klab", "project", "list"])).contains("Freelance"));
    assert!(
        !psa(
            &home,
            &[
                "--space",
                "klab",
                "add",
                "--date",
                "2026-09-02",
                "--hours",
                "1",
                "--description",
                "Wrong space",
                "--project",
                "1",
            ],
        )
        .status
        .success()
    );
    let isolated = stdout(psa(
        &home,
        &["--space", "klab", "project", "create", "Klab Project"],
    ));
    assert!(isolated.contains("Project #3"));
    stdout(psa(
        &home,
        &[
            "--space",
            "klab",
            "task",
            "create",
            "--project",
            "3",
            "Local task",
        ],
    ));
    stdout(psa(
        &home,
        &[
            "--space",
            "klab",
            "add",
            "--date",
            "2026-09-02",
            "--hours",
            "3",
            "--description",
            "Local-only",
            "--project",
            "3",
            "--task",
            "3",
        ],
    ));
    let local_only_json = stdout(psa(
        &home,
        &["--space", "klab", "week", "2026-09-02", "--json"],
    ));
    let local_only: serde_json::Value =
        serde_json::from_str(&local_only_json).expect("week JSON is valid");
    assert!(local_only["entries"][0]["project_id"].is_null());
    assert_eq!(local_only["entries"][0]["local_project_id"], 3);
    assert!(stdout(psa(&home, &["project", "list"])).contains("Freelance"));
}

#[test]
fn config_show_uses_defaults_without_creating_a_config_file() {
    let home = tempfile::tempdir().expect("temporary HOME");
    let output = stdout(psa(&home, &["config", "show"]));

    assert!(output.contains("\"activeSpace\": \"default\""));
    assert!(output.contains("\"spaces\": {"));
    assert!(output.contains("\"provider\": \"local\""));
    assert!(output.contains("\"options\": {}"));
    assert!(
        !AppPaths::for_home(home.path().to_path_buf())
            .config_file
            .exists()
    );
}

#[test]
fn doctor_accepts_local_provider_without_remote_configuration() {
    let home = tempfile::tempdir().expect("temporary HOME");
    let output = psa(&home, &["doctor"]);
    assert!(output.status.success());
    let out = String::from_utf8(output.stdout).expect("UTF-8 output");
    assert!(out.contains("✓ Datenbank lesbar"));
    assert!(!out.contains("environmentUrl"));
    assert!(!out.contains("Angemeldet"));
}
