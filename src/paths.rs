use directories::BaseDirs;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// User-facing configuration, data and authentication-cache locations.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub legacy_dir: PathBuf,
    pub config_file: PathBuf,
    pub token_cache_file: PathBuf,
    pub db_file: PathBuf,
}

impl AppPaths {
    /// Uses the same XDG-style paths under the home directory on every platform.
    pub fn for_home(home: PathBuf) -> Self {
        Self::from_dirs(
            home.join(".config").join("worklog"),
            home.join(".local").join("share").join("worklog"),
            home.join(".psa-tool"),
        )
    }

    fn from_dirs(config_dir: PathBuf, data_dir: PathBuf, legacy_dir: PathBuf) -> Self {
        Self {
            config_file: config_dir.join("config.json"),
            token_cache_file: data_dir.join("token_cache.json"),
            db_file: data_dir.join("worklog.sqlite3"),
            config_dir,
            data_dir,
            legacy_dir,
        }
    }

    /// Returns paths with a space-specific authentication cache.
    pub fn for_space(&self, space_id: &str) -> Self {
        let mut paths = self.clone();
        if space_id != "default" {
            paths.token_cache_file = self
                .data_dir
                .join("spaces")
                .join(space_id)
                .join("token_cache.json");
        }
        paths
    }

    pub fn discover() -> io::Result<Self> {
        let base_dirs = BaseDirs::new().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "home directory could not be determined",
            )
        })?;
        Ok(Self::for_home(base_dirs.home_dir().to_path_buf()))
    }

    /// Creates private application directories and copies legacy files to their
    /// new locations when those locations do not already contain data.
    #[cfg(unix)]
    pub fn ensure_app_dir(&self) -> io::Result<()> {
        ensure_private_dir(&self.config_dir)?;
        ensure_private_dir(&self.data_dir)?;
        if let Some(parent) = self.token_cache_file.parent() {
            ensure_private_dir(parent)?;
        }
        self.migrate_legacy_files()
    }

    #[cfg(not(unix))]
    pub fn ensure_app_dir(&self) -> io::Result<()> {
        fs::create_dir_all(&self.config_dir)?;
        fs::create_dir_all(&self.data_dir)?;
        if let Some(parent) = self.token_cache_file.parent() {
            fs::create_dir_all(parent)?;
        }
        self.migrate_legacy_files()
    }

    fn migrate_legacy_files(&self) -> io::Result<()> {
        copy_if_missing(
            &self.legacy_dir.join("config.json"),
            &self.config_file,
            true,
        )?;
        copy_if_missing(&self.legacy_dir.join("psa.sqlite3"), &self.db_file, false)?;
        copy_if_missing(
            &self.legacy_dir.join("psa.sqlite3-wal"),
            &sidecar_path(&self.db_file, "-wal"),
            false,
        )?;
        copy_if_missing(
            &self.legacy_dir.join("psa.sqlite3-journal"),
            &sidecar_path(&self.db_file, "-journal"),
            false,
        )?;
        copy_if_missing(
            &self.legacy_dir.join("token_cache.json"),
            &self.token_cache_file,
            true,
        )?;

        let old_spaces = self.legacy_dir.join("spaces");
        if old_spaces.is_dir() {
            for entry in fs::read_dir(old_spaces)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let old_cache = entry.path().join("token_cache.json");
                let new_cache = self
                    .data_dir
                    .join("spaces")
                    .join(entry.file_name())
                    .join("token_cache.json");
                copy_if_missing(&old_cache, &new_cache, true)?;
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
fn ensure_private_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn ensure_private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

fn copy_if_missing(source: &Path, destination: &Path, private_file: bool) -> io::Result<()> {
    if !source.is_file() || destination.exists() {
        return Ok(());
    }
    if let Some(parent) = destination.parent() {
        #[cfg(unix)]
        ensure_private_dir(parent)?;
        #[cfg(not(unix))]
        fs::create_dir_all(parent)?;
    }
    fs::copy(source, destination)?;
    if private_file {
        restrict_to_owner(destination)?;
    }
    Ok(())
}

fn sidecar_path(database: &Path, suffix: &str) -> PathBuf {
    let mut path = database.as_os_str().to_owned();
    path.push(suffix);
    PathBuf::from(path)
}

#[cfg(unix)]
fn restrict_to_owner(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict_to_owner(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_separate_platform_style_config_and_data_directories() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().to_path_buf());

        assert_eq!(paths.config_file.parent(), Some(paths.config_dir.as_path()));
        assert_eq!(paths.db_file.parent(), Some(paths.data_dir.as_path()));
        assert_eq!(
            paths.for_space("konplan").token_cache_file,
            paths.data_dir.join("spaces/konplan/token_cache.json")
        );
        assert_eq!(paths.config_dir, home.path().join(".config/worklog"));
        assert_eq!(paths.data_dir, home.path().join(".local/share/worklog"));
    }

    #[test]
    fn copies_legacy_files_without_removing_the_originals() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().to_path_buf());
        fs::create_dir_all(paths.legacy_dir.join("spaces/konplan"))
            .expect("create legacy directories");
        for (path, content) in [
            ("config.json", "legacy config"),
            ("psa.sqlite3", "legacy database"),
            ("psa.sqlite3-wal", "legacy wal"),
            ("psa.sqlite3-journal", "legacy journal"),
            ("token_cache.json", "legacy token"),
            ("spaces/konplan/token_cache.json", "space token"),
        ] {
            fs::write(paths.legacy_dir.join(path), content).expect("write legacy file");
        }

        paths.ensure_app_dir().expect("migrate legacy files");

        assert_eq!(
            fs::read_to_string(&paths.config_file).unwrap(),
            "legacy config"
        );
        assert_eq!(
            fs::read_to_string(&paths.db_file).unwrap(),
            "legacy database"
        );
        assert_eq!(
            fs::read_to_string(sidecar_path(&paths.db_file, "-wal")).unwrap(),
            "legacy wal"
        );
        assert_eq!(
            fs::read_to_string(sidecar_path(&paths.db_file, "-journal")).unwrap(),
            "legacy journal"
        );
        assert_eq!(
            fs::read_to_string(&paths.token_cache_file).unwrap(),
            "legacy token"
        );
        assert_eq!(
            fs::read_to_string(paths.for_space("konplan").token_cache_file).unwrap(),
            "space token"
        );
        assert!(paths.legacy_dir.join("config.json").exists());
    }

    #[test]
    fn does_not_overwrite_files_already_in_the_new_locations() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().to_path_buf());
        fs::create_dir_all(&paths.legacy_dir).expect("create legacy directory");
        fs::create_dir_all(&paths.config_dir).expect("create config directory");
        fs::write(paths.legacy_dir.join("config.json"), "old").unwrap();
        fs::write(&paths.config_file, "new").unwrap();

        paths.ensure_app_dir().expect("ensure app paths");

        assert_eq!(fs::read_to_string(&paths.config_file).unwrap(), "new");
    }
}
