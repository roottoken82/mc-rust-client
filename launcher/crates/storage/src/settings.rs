//! Global launcher settings (key/value JSON store). Profile-scoped settings
//! live on the profile row itself (see [`crate::profiles`]).

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::db::Database;
use crate::error::Result;

/// Key under which the launcher-level theme lives.
pub const KEY_THEME: &str = "theme";
/// Key under which launcher-level preferences live (language, data dir mode…).
pub const KEY_LAUNCHER: &str = "launcher";

pub struct SettingsStore {
    db: Database,
}

impl SettingsStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn set_json<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let raw = serde_json::to_string(value)?;
        self.db.conn().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            (key, raw),
        )?;
        Ok(())
    }

    pub fn get_json<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let conn = self.db.conn();
        let raw: Option<String> = conn
            .query_row("SELECT value FROM settings WHERE key = ?1", (key,), |r| {
                r.get(0)
            })
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })?;
        raw.map(|r| serde_json::from_str(&r).map_err(Into::into))
            .transpose()
    }

    pub fn delete(&self, key: &str) -> Result<()> {
        self.db
            .conn()
            .execute("DELETE FROM settings WHERE key = ?1", (key,))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn roundtrip_and_overwrite() {
        let db = Database::in_memory().unwrap();
        let store = SettingsStore::new(db);
        assert!(store.get_json::<serde_json::Value>("k").unwrap().is_none());

        store.set_json("k", &json!({"a": 1})).unwrap();
        assert_eq!(
            store.get_json::<serde_json::Value>("k").unwrap(),
            Some(json!({"a": 1}))
        );

        store.set_json("k", &json!({"a": 2})).unwrap();
        assert_eq!(
            store.get_json::<serde_json::Value>("k").unwrap(),
            Some(json!({"a": 2}))
        );

        store.delete("k").unwrap();
        assert!(store.get_json::<serde_json::Value>("k").unwrap().is_none());
    }
}
