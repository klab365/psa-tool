use crate::{
    domain::{
        project::Project,
        remote_id::{ProviderId, ProviderRemoteId},
        task::Task,
    },
    model::TimeEntry,
    paths::AppPaths,
};
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, Row, params};

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS spaces (
id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS projects (
id INTEGER PRIMARY KEY AUTOINCREMENT, space_id TEXT NOT NULL,
name TEXT NOT NULL, dataverse_id TEXT, created_at TEXT NOT NULL,
UNIQUE (space_id, id), UNIQUE (space_id, dataverse_id),
FOREIGN KEY (space_id) REFERENCES spaces(id));
CREATE TABLE IF NOT EXISTS tasks (
id INTEGER PRIMARY KEY AUTOINCREMENT, space_id TEXT NOT NULL,
project_id INTEGER, name TEXT NOT NULL, dataverse_id TEXT, created_at TEXT NOT NULL,
UNIQUE (space_id, id), UNIQUE (space_id, dataverse_id),
FOREIGN KEY (space_id) REFERENCES spaces(id));
CREATE TABLE IF NOT EXISTS time_entries (
id INTEGER PRIMARY KEY AUTOINCREMENT, space_id TEXT NOT NULL DEFAULT 'default',
work_date TEXT NOT NULL, project_id TEXT, project_name TEXT, local_project_id INTEGER,
task_id TEXT, task_name TEXT, local_task_id INTEGER, hours REAL NOT NULL, description TEXT,
remote_id TEXT, status TEXT NOT NULL DEFAULT 'new', entry_status TEXT, error TEXT,
created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
FOREIGN KEY (space_id) REFERENCES spaces(id));
CREATE TABLE IF NOT EXISTS time_entry_remote_ids (
entry_id INTEGER NOT NULL REFERENCES time_entries(id) ON DELETE CASCADE,
provider_id TEXT NOT NULL, remote_id TEXT NOT NULL,
PRIMARY KEY (entry_id, provider_id), UNIQUE (provider_id, remote_id));";
const SCHEMA_VERSION: i64 = 5;

#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("could not initialize local database: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("could not create application directory: {0}")]
    Io(#[from] std::io::Error),
}
impl TimeEntry {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            space_id: row.get("space_id")?,
            work_date: row.get("work_date")?,
            project_id: row.get("project_id")?,
            project_name: row.get("project_name")?,
            local_project_id: row.get("local_project_id")?,
            task_id: row.get("task_id")?,
            local_task_id: row.get("local_task_id")?,
            task_name: row.get("task_name")?,
            hours: row.get("hours")?,
            description: row.get("description")?,
            remote_id: row.get("remote_id")?,
            remote_ids: Vec::new(),
            status: row.get("status")?,
            entry_status: row.get("entry_status")?,
            error: row.get("error")?,
        })
    }
}

fn now() -> String {
    Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn create_space(c: &Connection, id: &str, name: &str) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO spaces (id, name, created_at) VALUES (?, ?, ?)",
        params![id, name, now()],
    )?;
    Ok(())
}

pub fn list_spaces(c: &Connection) -> rusqlite::Result<Vec<crate::domain::space::Space>> {
    let mut statement = c.prepare("SELECT id, name FROM spaces ORDER BY name COLLATE NOCASE")?;
    statement
        .query_map([], |row| {
            Ok(crate::domain::space::Space {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect()
}

pub fn space_exists(c: &Connection, id: &str) -> rusqlite::Result<bool> {
    c.query_row(
        "SELECT EXISTS(SELECT 1 FROM spaces WHERE id=?)",
        [id],
        |row| row.get(0),
    )
}

fn project_from_row(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get("id")?,
        space_id: row.get("space_id")?,
        name: row.get("name")?,
        dataverse_id: row.get("dataverse_id")?,
    })
}

fn task_from_row(row: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get("id")?,
        space_id: row.get("space_id")?,
        project_id: row.get("project_id")?,
        name: row.get("name")?,
        dataverse_id: row.get("dataverse_id")?,
    })
}

pub fn create_project(
    c: &Connection,
    space_id: &str,
    name: &str,
    dataverse_id: Option<&str>,
) -> rusqlite::Result<Project> {
    c.execute(
        "INSERT INTO projects (space_id, name, dataverse_id, created_at) VALUES (?, ?, ?, ?)",
        params![space_id, name, dataverse_id, now()],
    )?;
    get_project(c, space_id, c.last_insert_rowid())?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

pub fn list_projects(c: &Connection, space_id: &str) -> rusqlite::Result<Vec<Project>> {
    let mut statement = c.prepare(
        "SELECT id, space_id, name, dataverse_id FROM projects WHERE space_id=? ORDER BY name COLLATE NOCASE, id",
    )?;
    statement.query_map([space_id], project_from_row)?.collect()
}

pub fn get_project(c: &Connection, space_id: &str, id: i64) -> rusqlite::Result<Option<Project>> {
    c.query_row(
        "SELECT id, space_id, name, dataverse_id FROM projects WHERE space_id=? AND id=?",
        params![space_id, id],
        project_from_row,
    )
    .optional()
}

pub fn update_project(c: &Connection, project: &Project) -> rusqlite::Result<()> {
    let updated = c.execute(
        "UPDATE projects SET name=?, dataverse_id=? WHERE space_id=? AND id=?",
        params![
            project.name,
            project.dataverse_id,
            project.space_id,
            project.id
        ],
    )?;
    if updated == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    c.execute(
        "UPDATE time_entries SET project_name=?, project_id=?,
         status=CASE WHEN status='synced' THEN 'modified' ELSE status END,
         error=NULL, updated_at=?
         WHERE space_id=? AND local_project_id=? AND status!='deleted'",
        params![
            project.name,
            project.dataverse_id,
            now(),
            project.space_id,
            project.id
        ],
    )?;
    Ok(())
}

pub fn delete_project(c: &Connection, space_id: &str, id: i64) -> rusqlite::Result<()> {
    let dependencies: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM tasks WHERE space_id=? AND project_id=?)
          OR EXISTS(SELECT 1 FROM time_entries WHERE space_id=? AND local_project_id=?)",
        params![space_id, id, space_id, id],
        |row| row.get(0),
    )?;
    if dependencies {
        return Err(rusqlite::Error::InvalidParameterName(
            "project is referenced by tasks or time entries".into(),
        ));
    }
    let deleted = c.execute(
        "DELETE FROM projects WHERE space_id=? AND id=?",
        params![space_id, id],
    )?;
    if deleted == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

pub fn create_task(
    c: &Connection,
    space_id: &str,
    project_id: Option<i64>,
    name: &str,
    dataverse_id: Option<&str>,
) -> rusqlite::Result<Task> {
    if let Some(project_id) = project_id
        && get_project(c, space_id, project_id)?.is_none()
    {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    c.execute(
        "INSERT INTO tasks (space_id, project_id, name, dataverse_id, created_at) VALUES (?, ?, ?, ?, ?)",
        params![space_id, project_id, name, dataverse_id, now()],
    )?;
    get_task(c, space_id, c.last_insert_rowid())?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

pub fn list_tasks(
    c: &Connection,
    space_id: &str,
    project_id: Option<i64>,
) -> rusqlite::Result<Vec<Task>> {
    let mut statement = c.prepare(
        "SELECT id, space_id, project_id, name, dataverse_id FROM tasks
         WHERE space_id=? AND (? IS NULL OR project_id=?) ORDER BY name COLLATE NOCASE, id",
    )?;
    statement
        .query_map(params![space_id, project_id, project_id], task_from_row)?
        .collect()
}

pub fn get_task(c: &Connection, space_id: &str, id: i64) -> rusqlite::Result<Option<Task>> {
    c.query_row(
        "SELECT id, space_id, project_id, name, dataverse_id FROM tasks WHERE space_id=? AND id=?",
        params![space_id, id],
        task_from_row,
    )
    .optional()
}

pub fn update_task(c: &Connection, task: &Task) -> rusqlite::Result<()> {
    if let Some(project_id) = task.project_id
        && get_project(c, &task.space_id, project_id)?.is_none()
    {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    let updated = c.execute(
        "UPDATE tasks SET project_id=?, name=?, dataverse_id=? WHERE space_id=? AND id=?",
        params![
            task.project_id,
            task.name,
            task.dataverse_id,
            task.space_id,
            task.id
        ],
    )?;
    if updated == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    c.execute(
        "UPDATE time_entries SET task_name=?, task_id=?,
         status=CASE WHEN status='synced' THEN 'modified' ELSE status END,
         error=NULL, updated_at=?
         WHERE space_id=? AND local_task_id=? AND status!='deleted'",
        params![task.name, task.dataverse_id, now(), task.space_id, task.id],
    )?;
    Ok(())
}

pub fn delete_task(c: &Connection, space_id: &str, id: i64) -> rusqlite::Result<()> {
    let referenced: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM time_entries WHERE space_id=? AND local_task_id=?)",
        params![space_id, id],
        |row| row.get(0),
    )?;
    if referenced {
        return Err(rusqlite::Error::InvalidParameterName(
            "task is referenced by time entries".into(),
        ));
    }
    let deleted = c.execute(
        "DELETE FROM tasks WHERE space_id=? AND id=?",
        params![space_id, id],
    )?;
    if deleted == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

pub fn open(paths: &AppPaths) -> Result<Connection, DatabaseError> {
    paths.ensure_app_dir()?;
    let c = Connection::open(&paths.db_file)?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.execute_batch(SCHEMA)?;
    migrate(&c)?;
    Ok(c)
}
fn migrate(c: &Connection) -> rusqlite::Result<()> {
    let version: i64 = c.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(rusqlite::Error::InvalidQuery);
    }

    if version < 1 {
        let mut statement = c.prepare("PRAGMA table_info(time_entries)")?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        if !columns.iter().any(|column| column == "entry_status") {
            c.execute("ALTER TABLE time_entries ADD COLUMN entry_status TEXT", [])?;
        }
        c.pragma_update(None, "user_version", 1)?;
    }
    c.execute(
        "INSERT OR IGNORE INTO spaces (id, name, created_at) VALUES ('default', 'Default', ?)",
        [now()],
    )?;
    if version < 2 {
        c.execute(
            "INSERT INTO time_entry_remote_ids (entry_id, provider_id, remote_id)
             SELECT id, 'dataverse', remote_id FROM time_entries
             WHERE remote_id IS NOT NULL AND remote_id != ''",
            [],
        )?;
        c.pragma_update(None, "user_version", 2)?;
    }
    if version < 3 {
        let mut statement = c.prepare("PRAGMA table_info(time_entries)")?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        if !columns.iter().any(|column| column == "space_id") {
            c.execute(
                "ALTER TABLE time_entries ADD COLUMN space_id TEXT NOT NULL DEFAULT 'default'",
                [],
            )?;
        }
        c.pragma_update(None, "user_version", 3)?;
    }
    if version < 4 {
        c.execute_batch(
            "ALTER TABLE time_entry_remote_ids RENAME TO old_time_entry_remote_ids;
             CREATE TABLE time_entry_remote_ids (
                 entry_id INTEGER NOT NULL REFERENCES time_entries(id) ON DELETE CASCADE,
                 space_id TEXT NOT NULL, provider_id TEXT NOT NULL, remote_id TEXT NOT NULL,
                 PRIMARY KEY (entry_id, provider_id),
                 UNIQUE (space_id, provider_id, remote_id));
             INSERT INTO time_entry_remote_ids (entry_id, space_id, provider_id, remote_id)
             SELECT r.entry_id, e.space_id, r.provider_id, r.remote_id
             FROM old_time_entry_remote_ids r JOIN time_entries e ON e.id=r.entry_id;
             DROP TABLE old_time_entry_remote_ids;",
        )?;
        c.pragma_update(None, "user_version", 4)?;
    }
    if version < 5 {
        let mut statement = c.prepare("PRAGMA table_info(time_entries)")?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        if !columns.iter().any(|column| column == "local_project_id") {
            c.execute(
                "ALTER TABLE time_entries ADD COLUMN local_project_id INTEGER",
                [],
            )?;
        }
        if !columns.iter().any(|column| column == "local_task_id") {
            c.execute(
                "ALTER TABLE time_entries ADD COLUMN local_task_id INTEGER",
                [],
            )?;
        }
        c.execute_batch(
            "INSERT OR IGNORE INTO projects (space_id, name, dataverse_id, created_at)
             SELECT DISTINCT space_id,
                 COALESCE(NULLIF(project_name, ''), project_id), project_id, 'migrated'
             FROM time_entries
             WHERE project_id IS NOT NULL AND project_id != '';
             INSERT INTO projects (space_id, name, created_at)
             SELECT DISTINCT e.space_id, e.project_name, 'migrated'
             FROM time_entries e
             WHERE e.project_name IS NOT NULL AND e.project_name != '' AND e.project_id IS NULL
               AND NOT EXISTS (SELECT 1 FROM projects p WHERE p.space_id=e.space_id
                               AND p.name=e.project_name AND p.dataverse_id IS NULL);
             UPDATE time_entries
             SET local_project_id=(SELECT p.id FROM projects p
                 WHERE p.space_id=time_entries.space_id AND
                     ((time_entries.project_id IS NOT NULL AND p.dataverse_id=time_entries.project_id)
                      OR (time_entries.project_id IS NULL AND p.dataverse_id IS NULL
                          AND p.name=time_entries.project_name)) LIMIT 1)
             WHERE project_id IS NOT NULL OR project_name IS NOT NULL;
             INSERT OR IGNORE INTO tasks (space_id, project_id, name, dataverse_id, created_at)
             SELECT DISTINCT e.space_id, e.local_project_id,
                 COALESCE(NULLIF(e.task_name, ''), e.task_id), e.task_id, 'migrated'
             FROM time_entries e
             WHERE e.task_id IS NOT NULL AND e.task_id != '';
             INSERT INTO tasks (space_id, project_id, name, created_at)
             SELECT DISTINCT e.space_id, e.local_project_id, e.task_name, 'migrated'
             FROM time_entries e
             WHERE e.task_name IS NOT NULL AND e.task_name != '' AND e.task_id IS NULL
               AND NOT EXISTS (SELECT 1 FROM tasks t WHERE t.space_id=e.space_id
                               AND t.project_id IS e.local_project_id
                               AND t.name=e.task_name AND t.dataverse_id IS NULL);
             UPDATE time_entries
             SET local_task_id=(SELECT t.id FROM tasks t
                 WHERE t.space_id=time_entries.space_id AND
                     ((time_entries.task_id IS NOT NULL AND t.dataverse_id=time_entries.task_id)
                      OR (time_entries.task_id IS NULL AND t.dataverse_id IS NULL
                          AND t.project_id IS time_entries.local_project_id
                          AND t.name=time_entries.task_name)) LIMIT 1)
             WHERE task_id IS NOT NULL OR task_name IS NOT NULL;",
        )?;
        c.pragma_update(None, "user_version", 5)?;
    }
    Ok(())
}
pub fn get(c: &Connection, space_id: &str, id: i64) -> rusqlite::Result<Option<TimeEntry>> {
    let mut entry = c
        .query_row(
            "SELECT * FROM time_entries WHERE space_id=? AND id=?",
            params![space_id, id],
            TimeEntry::from_row,
        )
        .optional()?;
    if let Some(entry) = &mut entry {
        load_remote_ids(c, entry)?;
    }
    Ok(entry)
}

fn load_remote_ids(c: &Connection, entry: &mut TimeEntry) -> rusqlite::Result<()> {
    let mut statement = c.prepare(
        "SELECT provider_id, remote_id FROM time_entry_remote_ids WHERE entry_id=? ORDER BY provider_id",
    )?;
    entry.remote_ids = statement
        .query_map([entry.id], |row| {
            Ok(ProviderRemoteId::new(
                entry.space_id.clone(),
                ProviderId::new(row.get::<_, String>(0)?),
                row.get::<_, String>(1)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(())
}

pub fn by_remote_id(
    c: &Connection,
    remote_id: &ProviderRemoteId,
) -> rusqlite::Result<Option<TimeEntry>> {
    let id = c
        .query_row(
            "SELECT entry_id FROM time_entry_remote_ids WHERE space_id=? AND provider_id=? AND remote_id=?",
            params![remote_id.space_id, remote_id.provider.as_str(), remote_id.value],
            |row| row.get(0),
        )
        .optional()?;
    match id {
        Some(id) => get(c, &remote_id.space_id, id),
        None => Ok(None),
    }
}
pub fn list(
    c: &Connection,
    space_id: &str,
    from: Option<&str>,
    to: Option<&str>,
    deleted: bool,
) -> rusqlite::Result<Vec<TimeEntry>> {
    let mut q = "SELECT * FROM time_entries WHERE space_id=?1".to_string();
    if from.is_some() {
        q.push_str(" AND work_date >= ?2")
    };
    if to.is_some() {
        q.push_str(if from.is_some() {
            " AND work_date <= ?3"
        } else {
            " AND work_date <= ?2"
        })
    };
    if !deleted {
        q.push_str(" AND status != 'deleted'")
    };
    q.push_str(" ORDER BY work_date DESC,id DESC");
    let mut s = c.prepare(&q)?;
    let rows = match (from, to) {
        (Some(a), Some(b)) => s.query_map(params![space_id, a, b], TimeEntry::from_row)?,
        (Some(a), None) => s.query_map(params![space_id, a], TimeEntry::from_row)?,
        (None, Some(b)) => s.query_map(params![space_id, b], TimeEntry::from_row)?,
        (None, None) => s.query_map([space_id], TimeEntry::from_row)?,
    };
    let mut entries = rows.collect::<Result<Vec<_>, _>>()?;
    for entry in &mut entries {
        load_remote_ids(c, entry)?;
    }
    Ok(entries)
}
pub fn pending(c: &Connection, space_id: &str) -> rusqlite::Result<Vec<TimeEntry>> {
    let mut s = c.prepare(
        "SELECT * FROM time_entries WHERE space_id=? AND status IN ('new','modified','deleted') ORDER BY id",
    )?;
    let mut entries = s
        .query_map([space_id], TimeEntry::from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    for entry in &mut entries {
        load_remote_ids(c, entry)?;
    }
    Ok(entries)
}
pub fn insert(
    c: &mut Connection,
    space_id: &str,
    e: &TimeEntry,
    remote: Option<&ProviderRemoteId>,
    status: &str,
) -> rusqlite::Result<i64> {
    if remote.is_some_and(|remote| remote.space_id != space_id) {
        return Err(rusqlite::Error::InvalidParameterName(
            "remote ID belongs to a different space".into(),
        ));
    }
    let transaction = c.transaction()?;
    let n = now();
    let legacy_remote = remote
        .filter(|remote| remote.provider.as_str() == "dataverse")
        .map(|remote| remote.value.as_str());
    transaction.execute("INSERT INTO time_entries (space_id,work_date,project_id,project_name,local_project_id,task_id,task_name,local_task_id,hours,description,remote_id,status,entry_status,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",params![space_id,e.work_date,e.project_id,e.project_name,e.local_project_id,e.task_id,e.task_name,e.local_task_id,e.hours,e.description,legacy_remote,status,e.entry_status,n,n])?;
    let id = transaction.last_insert_rowid();
    if let Some(remote) = remote {
        transaction.execute(
            "INSERT INTO time_entry_remote_ids (entry_id, space_id, provider_id, remote_id) VALUES (?, ?, ?, ?)",
            params![id, space_id, remote.provider.as_str(), remote.value],
        )?;
    }
    transaction.commit()?;
    Ok(id)
}
pub fn update_synced(
    c: &Connection,
    space_id: &str,
    id: i64,
    e: &TimeEntry,
) -> rusqlite::Result<()> {
    c.execute("UPDATE time_entries SET work_date=?,project_id=?,project_name=?,local_project_id=?,task_id=?,task_name=?,local_task_id=?,hours=?,description=?,entry_status=?,status='synced',error=NULL,updated_at=? WHERE space_id=? AND id=?",params![e.work_date,e.project_id,e.project_name,e.local_project_id,e.task_id,e.task_name,e.local_task_id,e.hours,e.description,e.entry_status,now(),space_id,id])?;
    Ok(())
}

/// Persists a local edit. Entries that were never synced stay `new`; already
/// synced entries become `modified` so the next `worklog sync` pushes the change.
pub fn update_local(
    c: &Connection,
    space_id: &str,
    id: i64,
    e: &TimeEntry,
) -> rusqlite::Result<()> {
    c.execute("UPDATE time_entries SET work_date=?,project_id=?,project_name=?,local_project_id=?,task_id=?,task_name=?,local_task_id=?,hours=?,description=?,status=CASE WHEN EXISTS (SELECT 1 FROM time_entry_remote_ids WHERE entry_id=time_entries.id) THEN 'modified' ELSE 'new' END,error=NULL,updated_at=? WHERE space_id=? AND id=?",params![e.work_date,e.project_id,e.project_name,e.local_project_id,e.task_id,e.task_name,e.local_task_id,e.hours,e.description,now(),space_id,id])?;
    Ok(())
}
pub fn mark_deleted(c: &Connection, space_id: &str, id: i64) -> rusqlite::Result<bool> {
    let Some(e) = get(c, space_id, id)? else {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    };
    if !e.remote_ids.is_empty() {
        c.execute(
            "UPDATE time_entries SET status='deleted',error=NULL,updated_at=? WHERE space_id=? AND id=?",
            params![now(), space_id, id],
        )?;
        Ok(false)
    } else {
        delete(c, space_id, id)?;
        Ok(true)
    }
}
pub fn delete(c: &Connection, space_id: &str, id: i64) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM time_entries WHERE space_id=? AND id=?",
        params![space_id, id],
    )?;
    Ok(())
}

/// Undoes a pending deletion. Returns `false` when the entry is not marked as
/// deleted, and an error when the entry no longer exists.
pub fn restore(c: &Connection, space_id: &str, id: i64) -> rusqlite::Result<bool> {
    let Some(entry) = get(c, space_id, id)? else {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    };
    if entry.status != "deleted" {
        return Ok(false);
    }
    c.execute(
        "UPDATE time_entries SET status='synced', error=NULL, updated_at=? WHERE space_id=? AND id=?",
        params![now(), space_id, id],
    )?;
    Ok(true)
}
pub fn synced(
    c: &mut Connection,
    space_id: &str,
    id: i64,
    remote: &ProviderRemoteId,
) -> rusqlite::Result<()> {
    let transaction = c.transaction()?;
    let legacy_remote = (remote.provider.as_str() == "dataverse").then_some(remote.value.as_str());
    let updated = transaction.execute(
        "UPDATE time_entries SET remote_id=COALESCE(?, remote_id),status='synced',error=NULL,updated_at=? WHERE space_id=? AND id=?",
        params![legacy_remote, now(), space_id, id],
    )?;
    if updated == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    transaction.execute(
        "INSERT INTO time_entry_remote_ids (entry_id, space_id, provider_id, remote_id) VALUES (?, ?, ?, ?) \
         ON CONFLICT(entry_id, provider_id) DO UPDATE SET space_id=excluded.space_id, remote_id=excluded.remote_id",
        params![id, space_id, remote.provider.as_str(), remote.value],
    )?;
    transaction.commit()?;
    Ok(())
}
pub fn error(c: &Connection, space_id: &str, id: i64, msg: &str) -> rusqlite::Result<()> {
    c.execute(
        "UPDATE time_entries SET error=?,updated_at=? WHERE space_id=? AND id=?",
        params![msg, now(), space_id, id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_remote_id_is_scoped_to_its_provider() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().into());
        let mut connection = open(&paths).expect("database opens");
        let entry = TimeEntry {
            id: 0,
            space_id: "default".into(),
            work_date: "2026-09-01".into(),
            project_id: None,
            project_name: None,
            local_project_id: None,
            task_id: None,
            task_name: None,
            local_task_id: None,
            hours: 1.0,
            description: None,
            remote_id: None,
            remote_ids: Vec::new(),
            status: "synced".into(),
            entry_status: None,
            error: None,
        };
        let alpha_id = ProviderRemoteId::new("default", ProviderId::new("alpha"), "same-id");
        let beta_id = ProviderRemoteId::new("default", ProviderId::new("beta"), "same-id");
        let first = insert(
            &mut connection,
            "default",
            &entry,
            Some(&alpha_id),
            "synced",
        )
        .expect("first provider entry is inserted");
        let second = insert(&mut connection, "default", &entry, Some(&beta_id), "synced")
            .expect("same ID for another provider is allowed");

        assert_eq!(
            by_remote_id(&connection, &alpha_id).unwrap().unwrap().id,
            first
        );
        assert_eq!(
            by_remote_id(&connection, &beta_id).unwrap().unwrap().id,
            second
        );
        create_space(&connection, "klab", "Klab").expect("second space is created");
        let klab_id = ProviderRemoteId::new("klab", ProviderId::new("alpha"), "same-id");
        let klab_entry = insert(&mut connection, "klab", &entry, Some(&klab_id), "synced")
            .expect("same provider ID is permitted in a different space");
        assert_eq!(
            by_remote_id(&connection, &klab_id).unwrap().unwrap().id,
            klab_entry
        );
        assert_eq!(
            list(&connection, "klab", None, None, true).unwrap().len(),
            1
        );
        assert!(
            insert(
                &mut connection,
                "default",
                &entry,
                Some(&alpha_id),
                "synced"
            )
            .is_err()
        );
        assert_eq!(
            list(&connection, "default", None, None, true)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn migrates_existing_database_without_losing_entries() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().into());
        paths.ensure_app_dir().expect("app directory is created");
        let old = Connection::open(&paths.db_file).expect("legacy database is opened");
        old.execute_batch(
            "CREATE TABLE time_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                work_date TEXT NOT NULL,
                project_id TEXT,
                project_name TEXT,
                task_id TEXT,
                task_name TEXT,
                hours REAL NOT NULL,
                description TEXT,
                remote_id TEXT,
                status TEXT NOT NULL DEFAULT 'new',
                error TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            INSERT INTO time_entries
                (work_date, project_id, project_name, task_id, task_name, hours, description, remote_id, status, created_at, updated_at)
            VALUES ('2026-09-01', 'legacy-project', 'Existing project', 'legacy-task', 'Existing task', 7.5, 'Preserved', 'legacy-remote', 'synced', 'created', 'updated');",
        )
        .expect("legacy schema and row are inserted");
        drop(old);

        let migrated = open(&paths).expect("legacy database is migrated");
        let entry = get(&migrated, "default", 1)
            .expect("existing entry is readable")
            .expect("existing entry is preserved");
        assert_eq!(entry.space_id, "default");
        assert_eq!(entry.project_name.as_deref(), Some("Existing project"));
        assert!(entry.local_project_id.is_some());
        assert!(entry.local_task_id.is_some());
        let migrated_project = list_projects(&migrated, "default").unwrap().remove(0);
        assert_eq!(migrated_project.name, "Existing project");
        assert_eq!(
            migrated_project.dataverse_id.as_deref(),
            Some("legacy-project")
        );
        assert_eq!(
            list_tasks(&migrated, "default", entry.local_project_id).unwrap()[0].name,
            "Existing task"
        );
        assert_eq!(entry.description.as_deref(), Some("Preserved"));
        assert_eq!(entry.remote_id.as_deref(), Some("legacy-remote"));
        assert_eq!(
            entry.remote_ids,
            vec![ProviderRemoteId::new(
                "default",
                ProviderId::new("dataverse"),
                "legacy-remote"
            )]
        );
        assert_eq!(entry.entry_status, None);
        let version: i64 = migrated
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("schema version is readable");
        assert_eq!(version, SCHEMA_VERSION);
    }
}
