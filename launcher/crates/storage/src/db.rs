use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

use crate::error::{Result, StorageError};
use crate::migrate;

/// A small wrapper around a single SQLite connection guarded by a mutex.
/// Open with [`Database::open`] (file) or [`Database::in_memory`] (tests).
pub struct Database {
    path: PathBuf,
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|source| StorageError::Io {
                path: dir.display().to_string(),
                source,
            })?;
        }
        let conn = Connection::open(&path)?;
        let db = Self {
            path,
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    /// An in-memory database used by tests.
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            path: PathBuf::from(":memory:"),
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    /// Path this database was opened at.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Borrow the connection. Panics only if the mutex is poisoned, which
    /// indicates a bug elsewhere.
    pub fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().expect("storage mutex poisoned")
    }

    fn migrate(&self) -> Result<()> {
        let mut conn = self.conn();
        migrate::run(&mut conn)
    }
}
