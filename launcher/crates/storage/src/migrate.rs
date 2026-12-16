//! Forward-only schema migrations tracked via `PRAGMA user_version`.
//!
//! Add a new migration by appending to [`MIGRATIONS`] with the next version
//! number. Never edit an already-shipped migration.

use rusqlite::Connection;

use crate::error::{Result, StorageError};

/// `(target_version, sql)`. Applied in order inside a single transaction.
const MIGRATIONS: &[(i32, &str)] = &[(
    1,
    r#"
        CREATE TABLE profiles (
            id              TEXT PRIMARY KEY,
            name            TEXT NOT NULL,
            icon            TEXT NOT NULL DEFAULT 'default',
            game_version    TEXT NOT NULL,
            channel         TEXT NOT NULL DEFAULT 'release',
            loader_kind     TEXT NOT NULL DEFAULT 'vanilla',
            loader_version  TEXT,
            java_source     TEXT NOT NULL DEFAULT '{"source":"auto"}',
            memory_mb       INTEGER NOT NULL DEFAULT 4096,
            jvm_args        TEXT NOT NULL DEFAULT '[]',
            mods            TEXT NOT NULL DEFAULT '[]',
            resource_packs  TEXT NOT NULL DEFAULT '[]',
            instance_dir    TEXT NOT NULL,
            client_settings TEXT NOT NULL DEFAULT '{}',
            locked          INTEGER NOT NULL DEFAULT 0,
            last_played     INTEGER,
            created_at      INTEGER NOT NULL
        );

        CREATE TABLE settings (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        "#,
)];

/// Run all pending migrations.
pub fn run(conn: &mut Connection) -> Result<()> {
    let current = user_version(conn)?;
    let target = MIGRATIONS.last().map(|(v, _)| *v).unwrap_or(0);

    if current > target {
        return Err(StorageError::InvalidData(format!(
            "database schema version {current} is newer than supported {target}"
        ))
        .into());
    }

    for &(version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql).map_err(|e| StorageError::Migration {
            version,
            message: e.to_string(),
        })?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

fn user_version(conn: &Connection) -> Result<i32> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_db_reaches_latest_version() {
        let mut conn = Connection::open_in_memory().unwrap();
        run(&mut conn).unwrap();
        let v: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, MIGRATIONS.last().unwrap().0);
    }

    #[test]
    fn migrate_is_idempotent() {
        let mut conn = Connection::open_in_memory().unwrap();
        run(&mut conn).unwrap();
        run(&mut conn).unwrap();
        let v: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, MIGRATIONS.last().unwrap().0);
    }
}
