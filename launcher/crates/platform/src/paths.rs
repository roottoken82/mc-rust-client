//! Data-directory layout. All portable data lives under one configurable
//! root so the whole folder can be moved, with no hardcoded absolute paths.

use std::path::{Path, PathBuf};

use crate::error::{PlatformError, Result};
use crate::os;

/// How the data directory is chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataDirMode {
    /// Everything under the executable's folder (`<exe>/data`).
    Portable,
    /// OS user data directory (`%APPDATA%/Vesper`, `~/.local/share/Vesper`, …).
    Standard,
    /// An explicit user-chosen directory.
    Custom(PathBuf),
}

/// Resolved directory layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub versions_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub libraries_dir: PathBuf,
    pub runtimes_dir: PathBuf,
    pub mods_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub db_path: PathBuf,
}

impl Paths {
    /// Resolve the layout for a mode. In portable mode the data dir is derived
    /// from the currently running executable; when that cannot be determined
    /// (tests), pass an explicit override via `portable_root`.
    pub fn resolve(mode: DataDirMode, portable_root: Option<PathBuf>) -> Result<Self> {
        let data_dir = match mode {
            DataDirMode::Portable => match portable_root {
                Some(root) => root.join("data"),
                None => exe_dir()?.join("data"),
            },
            DataDirMode::Standard => os::standard_data_dir().ok_or(PlatformError::NoDataDir)?,
            DataDirMode::Custom(p) => p,
        };
        Ok(Self::from_root(data_dir))
    }

    /// Build a layout directly from a data directory root.
    pub fn from_root(data_dir: PathBuf) -> Self {
        Self {
            versions_dir: data_dir.join("versions"),
            assets_dir: data_dir.join("assets"),
            libraries_dir: data_dir.join("libraries"),
            runtimes_dir: data_dir.join("runtimes"),
            mods_dir: data_dir.join("mods"),
            logs_dir: data_dir.join("logs"),
            db_path: data_dir.join("vesper.sqlite"),
            data_dir,
        }
    }

    /// The isolated game directory for a profile (named by its instance dir).
    pub fn instance_dir(&self, instance: impl AsRef<Path>) -> PathBuf {
        self.versions_dir.join(instance)
    }

    /// Ensure the on-disk directories exist.
    pub fn ensure(&self) -> Result<()> {
        for dir in [
            &self.data_dir,
            &self.versions_dir,
            &self.assets_dir,
            &self.libraries_dir,
            &self.runtimes_dir,
            &self.mods_dir,
            &self.logs_dir,
        ] {
            std::fs::create_dir_all(dir).map_err(|source| PlatformError::Io {
                path: dir.display().to_string(),
                source,
            })?;
        }
        Ok(())
    }
}

fn exe_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe().map_err(|source| PlatformError::Io {
        path: "<current_exe>".to_string(),
        source,
    })?;
    Ok(exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(".")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env::temp_dir;

    #[test]
    fn portable_root_stays_inside_override() {
        let root = temp_dir().join(format!("vesper-portable-{}", std::process::id()));
        let paths = Paths::resolve(DataDirMode::Portable, Some(root.clone())).unwrap();
        assert!(paths.data_dir.starts_with(&root));
        assert_eq!(paths.db_path, paths.data_dir.join("vesper.sqlite"));
        assert_eq!(
            paths.instance_dir("profile-1"),
            paths.versions_dir.join("profile-1")
        );
    }

    #[test]
    fn ensure_creates_dirs() {
        let root = temp_dir().join(format!("vesper-ensure-{}", std::process::id()));
        let paths = Paths::from_root(root.join("data"));
        paths.ensure().unwrap();
        assert!(paths.db_path.parent().unwrap().exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
