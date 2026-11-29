//! Use cases for local projects and tasks.

use crate::{
    commands::AppContext,
    domain::{project::Project, task::Task},
};
use medi_rs::{MediCommand, medi_handler, medi_module};

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct CreateProject {
    pub name: String,
    pub dataverse_id: Option<String>,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct ListProjects;

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct UpdateProject {
    pub id: i64,
    pub name: Option<String>,
    pub dataverse_id: Option<String>,
    pub clear_dataverse_id: bool,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct DeleteProject {
    pub id: i64,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct CreateTask {
    pub project_id: i64,
    pub name: String,
    pub dataverse_id: Option<String>,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct ListTasks {
    pub project_id: Option<i64>,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct UpdateTask {
    pub id: i64,
    pub name: Option<String>,
    pub dataverse_id: Option<String>,
    pub clear_dataverse_id: bool,
}

#[derive(MediCommand)]
#[medi_command(return_type = String, error_type = String)]
pub struct DeleteTask {
    pub id: i64,
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        Err("Name must not be empty.".into())
    } else {
        Ok(())
    }
}

fn clean_dataverse_id(id: Option<String>) -> Option<String> {
    id.map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty())
}

fn project_label(project: &Project) -> String {
    let remote = project
        .dataverse_id
        .as_deref()
        .map(|id| format!(" [Dataverse: {id}]"))
        .unwrap_or_default();
    format!("Project #{} {}{}", project.id, project.name, remote)
}

fn task_label(task: &Task) -> String {
    let project = task
        .project_id
        .map(|id| format!(" (Project #{id})"))
        .unwrap_or_default();
    let remote = task
        .dataverse_id
        .as_deref()
        .map(|id| format!(" [Dataverse: {id}]"))
        .unwrap_or_default();
    format!("Task #{} {}{}{}", task.id, task.name, project, remote)
}

#[medi_handler]
async fn create_project(context: AppContext, command: CreateProject) -> Result<String, String> {
    validate_name(&command.name)?;
    let project = context.project_tasks.create_project(
        command.name.trim(),
        clean_dataverse_id(command.dataverse_id).as_deref(),
    )?;
    Ok(format!("Created {}", project_label(&project)))
}

#[medi_handler]
async fn list_projects(context: AppContext, _: ListProjects) -> Result<String, String> {
    let projects = context.project_tasks.list_projects()?;
    if projects.is_empty() {
        return Ok("No local projects.".into());
    }
    Ok(projects
        .iter()
        .map(project_label)
        .collect::<Vec<_>>()
        .join("\n"))
}

#[medi_handler]
async fn update_project(context: AppContext, command: UpdateProject) -> Result<String, String> {
    let mut project = context
        .project_tasks
        .get_project(command.id)?
        .ok_or_else(|| format!("Project #{} not found", command.id))?;
    if let Some(name) = command.name {
        validate_name(&name)?;
        project.name = name.trim().to_owned();
    }
    if command.clear_dataverse_id {
        project.dataverse_id = None;
    } else if command.dataverse_id.is_some() {
        project.dataverse_id = clean_dataverse_id(command.dataverse_id);
    }
    context.project_tasks.update_project(&project)?;
    Ok(format!("Updated {}", project_label(&project)))
}

#[medi_handler]
async fn delete_project(context: AppContext, command: DeleteProject) -> Result<String, String> {
    context.project_tasks.delete_project(command.id)?;
    Ok(format!("Deleted project #{}", command.id))
}

#[medi_handler]
async fn create_task(context: AppContext, command: CreateTask) -> Result<String, String> {
    validate_name(&command.name)?;
    let task = context.project_tasks.create_task(
        Some(command.project_id),
        command.name.trim(),
        clean_dataverse_id(command.dataverse_id).as_deref(),
    )?;
    Ok(format!("Created {}", task_label(&task)))
}

#[medi_handler]
async fn list_tasks(context: AppContext, command: ListTasks) -> Result<String, String> {
    let tasks = context.project_tasks.list_tasks(command.project_id)?;
    if tasks.is_empty() {
        return Ok("No local tasks.".into());
    }
    Ok(tasks.iter().map(task_label).collect::<Vec<_>>().join("\n"))
}

#[medi_handler]
async fn update_task(context: AppContext, command: UpdateTask) -> Result<String, String> {
    let mut task = context
        .project_tasks
        .get_task(command.id)?
        .ok_or_else(|| format!("Task #{} not found", command.id))?;
    if let Some(name) = command.name {
        validate_name(&name)?;
        task.name = name.trim().to_owned();
    }
    if command.clear_dataverse_id {
        task.dataverse_id = None;
    } else if command.dataverse_id.is_some() {
        task.dataverse_id = clean_dataverse_id(command.dataverse_id);
    }
    context.project_tasks.update_task(&task)?;
    Ok(format!("Updated {}", task_label(&task)))
}

#[medi_handler]
async fn delete_task(context: AppContext, command: DeleteTask) -> Result<String, String> {
    context.project_tasks.delete_task(command.id)?;
    Ok(format!("Deleted task #{}", command.id))
}

medi_module! {
    manifest projects_commands;
    commands {
        crate::commands::projects::CreateProject => crate::commands::projects::create_project;
        crate::commands::projects::ListProjects => crate::commands::projects::list_projects;
        crate::commands::projects::UpdateProject => crate::commands::projects::update_project;
        crate::commands::projects::DeleteProject => crate::commands::projects::delete_project;
        crate::commands::projects::CreateTask => crate::commands::projects::create_task;
        crate::commands::projects::ListTasks => crate::commands::projects::list_tasks;
        crate::commands::projects::UpdateTask => crate::commands::projects::update_task;
        crate::commands::projects::DeleteTask => crate::commands::projects::delete_task;
    }
}
