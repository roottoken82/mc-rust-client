//! Raw persistence for profiles. Domain rules live in the `profiles` crate;
//! this module owns the SQL and the column↔`Profile` mapping.

use chrono::{DateTime, Utc};
use uuid::Uuid;
use vesper_core::model::{Channel, LoaderConfig, LoaderKind, Profile};
use vesper_core::sync::SyncPayload;

use crate::db::Database;
use crate::error::{Result, StorageError};

pub struct ProfileStore {
    db: Database,
}

impl ProfileStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn insert(&self, profile: &Profile) -> Result<()> {
        let (java, jvm, mods, rp, settings) = encode(profile);
        self.db.conn().execute(
            r#"
            INSERT INTO profiles
                (id, name, icon, game_version, channel, loader_kind, loader_version,
                 java_source, memory_mb, jvm_args, mods, resource_packs, instance_dir,
                 client_settings, locked, last_played, created_at)
            VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
            "#,
            rusqlite::params![
                profile.id.to_string(),
                profile.name,
                profile.icon,
                profile.game_version,
                channel_str(profile.channel),
                profile.loader.kind.as_str(),
                profile.loader.version,
                java,
                profile.memory_mb,
                jvm,
                mods,
                rp,
                profile.instance_dir,
                settings,
                profile.locked as i64,
                profile.last_played.map(|t| t.timestamp_millis()),
                profile.created_at.timestamp_millis(),
            ],
        )?;
        Ok(())
    }

    pub fn update(&self, profile: &Profile) -> Result<()> {
        let (java, jvm, mods, rp, settings) = encode(profile);
        let n = self.db.conn().execute(
            r#"
            UPDATE profiles SET
                name = ?2, icon = ?3, game_version = ?4, channel = ?5,
                loader_kind = ?6, loader_version = ?7, java_source = ?8,
                memory_mb = ?9, jvm_args = ?10, mods = ?11, resource_packs = ?12,
                instance_dir = ?13, client_settings = ?14, locked = ?15,
                last_played = ?16, created_at = ?17
            WHERE id = ?1
            "#,
            rusqlite::params![
                profile.id.to_string(),
                profile.name,
                profile.icon,
                profile.game_version,
                channel_str(profile.channel),
                profile.loader.kind.as_str(),
                profile.loader.version,
                java,
                profile.memory_mb,
                jvm,
                mods,
                rp,
                profile.instance_dir,
                settings,
                profile.locked as i64,
                profile.last_played.map(|t| t.timestamp_millis()),
                profile.created_at.timestamp_millis(),
            ],
        )?;
        if n == 0 {
            return Err(StorageError::NotFound(profile.id.to_string()));
        }
        Ok(())
    }

    pub fn get(&self, id: Uuid) -> Result<Option<Profile>> {
        let conn = self.db.conn();
        let mut stmt = conn.prepare(
            "SELECT id,name,icon,game_version,channel,loader_kind,loader_version,java_source,\
             memory_mb,jvm_args,mods,resource_packs,instance_dir,client_settings,locked,\
             last_played,created_at FROM profiles WHERE id = ?1",
        )?;
        let mut rows = stmt.query((id.to_string(),))?;
        match rows.next()? {
            Some(row) => Ok(Some(decode(row)?)),
            None => Ok(None),
        }
    }

    pub fn list(&self) -> Result<Vec<Profile>> {
        let conn = self.db.conn();
        let mut stmt = conn.prepare(
            "SELECT id,name,icon,game_version,channel,loader_kind,loader_version,java_source,\
             memory_mb,jvm_args,mods,resource_packs,instance_dir,client_settings,locked,\
             last_played,created_at FROM profiles ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], decode)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete(&self, id: Uuid) -> Result<()> {
        let n = self
            .db
            .conn()
            .execute("DELETE FROM profiles WHERE id = ?1", (id.to_string(),))?;
        if n == 0 {
            return Err(StorageError::NotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn count(&self) -> Result<usize> {
        let n: i64 = self
            .db
            .conn()
            .query_row("SELECT COUNT(*) FROM profiles", [], |r| r.get(0))?;
        Ok(n as usize)
    }
}

fn channel_str(c: Channel) -> &'static str {
    match c {
        Channel::Release => "release",
        Channel::Snapshot => "snapshot",
    }
}

fn encode(p: &Profile) -> (String, String, String, String, String) {
    (
        serde_json::to_string(&p.java).expect("JavaSource serializes"),
        serde_json::to_string(&p.jvm_args).expect("jvm args serialize"),
        serde_json::to_string(&p.mods).expect("mods serialize"),
        serde_json::to_string(&p.resource_packs).expect("resource packs serialize"),
        serde_json::to_string(&p.client_settings).expect("client settings serialize"),
    )
}

fn decode(row: &rusqlite::Row<'_>) -> std::result::Result<Profile, rusqlite::Error> {
    let id: String = row.get(0)?;
    let name: String = row.get(1)?;
    let icon: String = row.get(2)?;
    let game_version: String = row.get(3)?;
    let channel: String = row.get(4)?;
    let loader_kind: String = row.get(5)?;
    let loader_version: Option<String> = row.get(6)?;
    let java_source: String = row.get(7)?;
    let memory_mb: i64 = row.get(8)?;
    let jvm_args: String = row.get(9)?;
    let mods: String = row.get(10)?;
    let resource_packs: String = row.get(11)?;
    let instance_dir: String = row.get(12)?;
    let client_settings: String = row.get(13)?;
    let locked: i64 = row.get(14)?;
    let last_played: Option<i64> = row.get(15)?;
    let created_at: i64 = row.get(16)?;

    Ok(Profile {
        id: Uuid::parse_str(&id).unwrap_or_default(),
        name,
        icon,
        game_version,
        channel: match channel.as_str() {
            "snapshot" => Channel::Snapshot,
            _ => Channel::Release,
        },
        loader: LoaderConfig {
            kind: LoaderKind::from_str(&loader_kind).unwrap_or_default(),
            version: loader_version,
        },
        java: serde_json::from_str(&java_source).unwrap_or_default(),
        memory_mb: memory_mb as u32,
        jvm_args: serde_json::from_str(&jvm_args).unwrap_or_default(),
        mods: serde_json::from_str(&mods).unwrap_or_default(),
        resource_packs: serde_json::from_str(&resource_packs).unwrap_or_default(),
        instance_dir,
        client_settings: serde_json::from_str(&client_settings)
            .unwrap_or_else(|_| SyncPayload::new(vesper_core::sync::Writer::Launcher)),
        locked: locked != 0,
        last_played: last_played
            .map(|ms| DateTime::from_timestamp_millis(ms).unwrap_or_else(Utc::now)),
        created_at: DateTime::from_timestamp_millis(created_at).unwrap_or_else(Utc::now),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vesper_core::model::{ModEntry, ResourcePackEntry};

    fn sample() -> Profile {
        let mut p = Profile::new(
            "Test",
            "1.21.4",
            LoaderConfig {
                kind: LoaderKind::Fabric,
                version: Some("0.16.9".into()),
            },
        );
        p.icon = "diamond".into();
        p.memory_mb = 8192;
        p.jvm_args = vec!["-Xms1G".into()];
        p.mods = vec![ModEntry {
            id: "modrinth:sodium".into(),
            name: "Sodium".into(),
            version_id: Some("v1".into()),
            file_name: "sodium.jar".into(),
            source: vesper_core::model::ModSource::Modrinth,
            enabled: true,
        }];
        p.resource_packs = vec![ResourcePackEntry {
            name: "Faithful".into(),
            file_name: "faithful.zip".into(),
            enabled: true,
        }];
        p
    }

    #[test]
    fn insert_get_update_delete_roundtrip() {
        let db = Database::in_memory().unwrap();
        let store = ProfileStore::new(db);
        let mut p = sample();
        store.insert(&p).unwrap();
        assert_eq!(store.count().unwrap(), 1);

        let got = store.get(p.id).unwrap().unwrap();
        assert_eq!(got.name, "Test");
        assert_eq!(got.loader.kind, LoaderKind::Fabric);
        assert_eq!(got.loader.version.as_deref(), Some("0.16.9"));
        assert_eq!(got.mods[0].name, "Sodium");
        assert_eq!(got.jvm_args, vec!["-Xms1G".to_string()]);
        assert_eq!(got.resource_packs[0].name, "Faithful");

        p.name = "Renamed".into();
        p.loader.version = Some("0.16.10".into());
        store.update(&p).unwrap();
        let got = store.get(p.id).unwrap().unwrap();
        assert_eq!(got.name, "Renamed");
        assert_eq!(got.loader.version.as_deref(), Some("0.16.10"));

        store.delete(p.id).unwrap();
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn list_is_sorted_and_missing_is_none() {
        let db = Database::in_memory().unwrap();
        let store = ProfileStore::new(db);
        let mut a = sample();
        a.name = "Alpha".into();
        let mut b = sample();
        b.name = "Beta".into();
        store.insert(&b).unwrap();
        store.insert(&a).unwrap();
        let list = store.list().unwrap();
        assert_eq!(list[0].name, "Alpha");
        assert_eq!(list[1].name, "Beta");
        assert!(store.get(Uuid::new_v4()).unwrap().is_none());
    }
}
