//! Domain-level profile operations on top of `storage::ProfileStore`.
//! Handles defaults, duplication, locking, sync ingestion and export/import.

use std::path::Path;

use chrono::Utc;
use uuid::Uuid;
use vesper_core::model::{LoaderConfig, Profile};
use vesper_core::sync::{SyncPayload, Writer};

use crate::defaults::{default_payload, with_defaults};
use crate::error::{ProfilesError, Result};
use storage::ProfileStore;

pub struct ProfileManager {
    store: ProfileStore,
}

impl ProfileManager {
    pub fn new(store: ProfileStore) -> Self {
        Self { store }
    }

    /// Create a new profile with canonical defaults and a unique instance dir.
    pub fn create(&self, name: &str, game_version: &str, loader: LoaderConfig) -> Result<Profile> {
        let name = Self::validate_name(name)?;
        if self.store.list()?.iter().any(|p| p.name == name) {
            return Err(ProfilesError::DuplicateName(name));
        }
        let mut profile = Profile::new(name, game_version, loader);
        profile.client_settings = default_payload();
        self.store.insert(&profile)?;
        Ok(profile)
    }

    pub fn list(&self) -> Result<Vec<Profile>> {
        Ok(self.store.list()?)
    }

    pub fn get(&self, id: Uuid) -> Result<Profile> {
        self.store
            .get(id)?
            .ok_or_else(|| ProfilesError::NotFound(id.to_string()))
    }

    /// Update a profile. Locked profiles are rejected; unlock with
    /// [`Self::set_locked`] first.
    pub fn update(&self, profile: &Profile) -> Result<()> {
        let existing = self
            .store
            .get(profile.id)?
            .ok_or_else(|| ProfilesError::NotFound(profile.id.to_string()))?;
        if existing.locked {
            return Err(ProfilesError::Locked(existing.name));
        }
        // Rename must not collide with a different profile.
        if let Some(other) = self
            .store
            .list()?
            .into_iter()
            .find(|p| p.id != profile.id && p.name == profile.name)
        {
            return Err(ProfilesError::DuplicateName(other.name));
        }
        Self::validate_name(&profile.name)?;
        Ok(self.store.update(profile)?)
    }

    pub fn set_locked(&self, id: Uuid, locked: bool) -> Result<()> {
        let mut p = self.get(id)?;
        p.locked = locked;
        Ok(self.store.update(&p)?)
    }

    /// Delete after an explicit unlock. Locked profiles must be unlocked first.
    pub fn delete(&self, id: Uuid) -> Result<()> {
        let p = self.get(id)?;
        if p.locked {
            return Err(ProfilesError::Locked(p.name));
        }
        Ok(self.store.delete(id)?)
    }

    pub fn duplicate(&self, id: Uuid, new_name: &str) -> Result<Profile> {
        let mut copy = self.get(id)?;
        copy.name = Self::validate_name(new_name)?;
        copy.id = Uuid::new_v4();
        copy.instance_dir = format!("profile-{}", copy.id);
        copy.last_played = None;
        copy.created_at = Utc::now();
        copy.locked = false;
        if self.store.list()?.iter().any(|p| p.name == copy.name) {
            return Err(ProfilesError::DuplicateName(copy.name));
        }
        self.store.insert(&copy)?;
        Ok(copy)
    }

    pub fn touch_played(&self, id: Uuid) -> Result<()> {
        let mut p = self.get(id)?;
        p.last_played = Some(Utc::now());
        Ok(self.store.update(&p)?)
    }

    /// Replace the launcher-owned client settings with `new` (a launcher-side
    /// edit always wins and bumps the timestamp).
    pub fn update_client_settings(&self, id: Uuid, new: SyncPayload) -> Result<()> {
        let mut p = self.get(id)?;
        if p.locked {
            return Err(ProfilesError::Locked(p.name));
        }
        let mut merged = new;
        merged.written_by = Writer::Launcher;
        merged.updated_at = vesper_core::sync::now_rfc3339();
        p.client_settings = merged;
        Ok(self.store.update(&p)?)
    }

    /// Adopt an in-game (mod-written) payload only if it is newer than the
    /// launcher's stored copy. Returns `true` if anything was persisted.
    pub fn ingest_mod_sync(&self, id: Uuid, incoming: &SyncPayload) -> Result<bool> {
        let mut p = self.get(id)?;
        if incoming.written_by != Writer::Mod {
            return Ok(false);
        }
        let incoming_ts = incoming.updated_at_instant()?;
        let stored_ts = p.client_settings.updated_at_instant()?;
        if incoming_ts <= stored_ts {
            return Ok(false);
        }
        p.client_settings = with_defaults(vesper_core::sync::merge(&p.client_settings, incoming));
        p.client_settings.written_by = Writer::Mod;
        self.store.update(&p)?;
        Ok(true)
    }

    fn validate_name(name: &str) -> Result<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ProfilesError::InvalidName(name.to_string()));
        }
        Ok(trimmed.to_string())
    }
}

/// File-level sync between a profile's stored settings and the instance
/// `vesper-sync.json`. Pure helpers; callers supply the instance directory.
pub mod file_sync {
    use super::*;

    /// Read the instance sync file (if present).
    pub fn read(instance_dir: &Path) -> Result<Option<SyncPayload>> {
        Ok(vesper_core::sync::load(
            &instance_dir.join(vesper_core::sync::SYNC_FILE_NAME),
        )?)
    }

    /// Write the launcher payload to the instance sync file.
    pub fn write(instance_dir: &Path, payload: &SyncPayload) -> Result<()> {
        let mut to_write = payload.clone();
        to_write.written_by = Writer::Launcher;
        Ok(vesper_core::sync::save(
            &instance_dir.join(vesper_core::sync::SYNC_FILE_NAME),
            &to_write,
        )?)
    }

    /// Reconcile disk with the launcher's stored settings:
    /// * mod file newer → adopt into `profile.client_settings` (returns `true`);
    /// * launcher settings newer/equal → rewrite the file with launcher data.
    pub fn reconcile(profile: &mut Profile, instance_dir: &Path) -> Result<Reconcile> {
        let Some(on_disk) = read(instance_dir)? else {
            write(instance_dir, &profile.client_settings)?;
            return Ok(Reconcile::WroteFile);
        };
        if on_disk.schema_version != vesper_core::sync::SCHEMA_VERSION {
            return Ok(Reconcile::SkippedUnsupported);
        }
        match on_disk.written_by {
            Writer::Mod => {
                if on_disk.updated_at_instant()? > profile.client_settings.updated_at_instant()? {
                    profile.client_settings =
                        with_defaults(vesper_core::sync::merge(&profile.client_settings, &on_disk));
                    profile.client_settings.written_by = Writer::Mod;
                    return Ok(Reconcile::IngestedMod);
                }
                write(instance_dir, &profile.client_settings)?;
                Ok(Reconcile::WroteFile)
            }
            Writer::Launcher => {
                // Launcher already wrote it; ensure our current settings win.
                write(instance_dir, &profile.client_settings)?;
                Ok(Reconcile::WroteFile)
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Reconcile {
        WroteFile,
        IngestedMod,
        SkippedUnsupported,
    }
}
