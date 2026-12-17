//! Domain model shared across the launcher crates. Storage formats are kept
//! separate in `storage`; these are the canonical in-memory shapes.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::sync::SyncPayload;

/// A Minecraft release channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Release,
    Snapshot,
}

/// A mod/loader platform. See [`crate::ids::loader`] for the wire strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    #[default]
    Vanilla,
    Forge,
    NeoForge,
    Fabric,
    Quilt,
}

impl LoaderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            LoaderKind::Vanilla => crate::ids::loader::VANILLA,
            LoaderKind::Forge => crate::ids::loader::FORGE,
            LoaderKind::NeoForge => crate::ids::loader::NEOFORGE,
            LoaderKind::Fabric => crate::ids::loader::FABRIC,
            LoaderKind::Quilt => crate::ids::loader::QUILT,
        }
    }

    pub const ALL: &[LoaderKind] = &[
        LoaderKind::Vanilla,
        LoaderKind::Forge,
        LoaderKind::NeoForge,
        LoaderKind::Fabric,
        LoaderKind::Quilt,
    ];

    /// Whether in-game Rosty features require this loader (Vanilla does not).
    pub fn supports_in_game_features(self) -> bool {
        self != LoaderKind::Vanilla
    }
}

impl std::str::FromStr for LoaderKind {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            crate::ids::loader::VANILLA => LoaderKind::Vanilla,
            crate::ids::loader::FORGE => LoaderKind::Forge,
            crate::ids::loader::NEOFORGE => LoaderKind::NeoForge,
            crate::ids::loader::FABRIC => LoaderKind::Fabric,
            crate::ids::loader::QUILT => LoaderKind::Quilt,
            _ => return Err(()),
        })
    }
}

/// The selected loader and, for non-vanilla, its version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LoaderConfig {
    pub kind: LoaderKind,
    /// Loader version (e.g. a Forge/NeoForge/Fabric version string). `None` for Vanilla.
    pub version: Option<String>,
}

/// Where the JVM for a profile comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum JavaSource {
    /// Let the launcher resolve the appropriate major version automatically
    /// (downloads a managed runtime when missing).
    #[default]
    Auto,
    /// Use a managed runtime of a specific major version (e.g. 17, 21).
    Managed { major: u32 },
    /// Use a user-selected java executable.
    Manual { executable: String },
}

/// A mod referenced by a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModEntry {
    /// Stable id: `modrinth:<slug>`, `curseforge:<project_id>`, or `file:<name>`.
    pub id: String,
    pub name: String,
    pub version_id: Option<String>,
    pub file_name: String,
    pub source: ModSource,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModSource {
    Modrinth,
    CurseForge,
    Local,
}

/// A resource pack referenced by a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourcePackEntry {
    pub name: String,
    pub file_name: String,
    pub enabled: bool,
}

/// A fully-resolved profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    /// Icon id from the built-in icon set.
    pub icon: String,
    pub game_version: String,
    pub channel: Channel,
    pub loader: LoaderConfig,
    pub java: JavaSource,
    pub memory_mb: u32,
    pub jvm_args: Vec<String>,
    pub mods: Vec<ModEntry>,
    pub resource_packs: Vec<ResourcePackEntry>,
    /// Instance directory name (relative to the versions dir), e.g. `profile-uuid`.
    pub instance_dir: String,
    /// In-game settings owned by this profile (hotkeys, HUD, features, theme).
    pub client_settings: SyncPayload,
    /// Whether the profile is locked against accidental edits/deletion.
    pub locked: bool,
    pub last_played: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: String::new(),
            icon: "default".to_string(),
            game_version: String::new(),
            channel: Channel::Release,
            loader: LoaderConfig::default(),
            java: JavaSource::Auto,
            memory_mb: 4096,
            jvm_args: Vec::new(),
            mods: Vec::new(),
            resource_packs: Vec::new(),
            instance_dir: String::new(),
            client_settings: SyncPayload::new(crate::sync::Writer::Launcher),
            locked: false,
            last_played: None,
            created_at: Utc::now(),
        }
    }
}

impl Profile {
    /// A new profile with sane defaults and a unique id.
    pub fn new(
        name: impl Into<String>,
        game_version: impl Into<String>,
        loader: LoaderConfig,
    ) -> Self {
        let id = Uuid::new_v4();
        Self {
            name: name.into(),
            game_version: game_version.into(),
            instance_dir: format!("profile-{id}"),
            loader,
            ..Default::default()
        }
    }

    /// The loader, for display and filtering.
    pub fn loader_label(&self) -> String {
        match (&self.loader.kind, &self.loader.version) {
            (LoaderKind::Vanilla, _) => "Vanilla".to_string(),
            (kind, Some(v)) => format!("{:?} {v}", kind),
            (kind, None) => format!("{kind:?}"),
        }
    }
}

/// Detect keybinding conflicts across a set of action→binding maps, keyed by
/// the non-modifier key. Returns bindings that collide (excluding identical
/// bindings for the same action).
pub fn find_key_conflicts(
    bindings: &BTreeMap<String, crate::sync::KeyBinding>,
) -> Vec<KeyConflict> {
    use std::collections::HashMap;
    let mut by_key: HashMap<(String, Vec<String>), Vec<String>> = HashMap::new();
    for (action, binding) in bindings {
        if binding.key == "key.keyboard.unknown" {
            continue;
        }
        by_key
            .entry((binding.key.clone(), binding.modifiers.clone()))
            .or_default()
            .push(action.clone());
    }
    let mut out = Vec::new();
    for (key, actions) in by_key {
        if actions.len() > 1 {
            out.push(KeyConflict {
                key: key.0,
                modifiers: key.1,
                actions,
            });
        }
    }
    out.sort_by(|a, b| a.actions[0].cmp(&b.actions[0]));
    out
}

/// A keybinding collision between two or more actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyConflict {
    pub key: String,
    pub modifiers: Vec<String>,
    pub actions: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::KeyBinding;

    #[test]
    fn loader_kind_roundtrips() {
        for kind in LoaderKind::ALL {
            assert_eq!(kind.as_str().parse::<LoaderKind>().ok(), Some(*kind));
        }
        assert_eq!("nope".parse::<LoaderKind>().ok(), None);
    }

    #[test]
    fn vanilla_has_no_in_game_features() {
        assert!(!LoaderKind::Vanilla.supports_in_game_features());
        assert!(LoaderKind::Fabric.supports_in_game_features());
    }

    #[test]
    fn conflicts_detected_and_unknown_ignored() {
        let mut map = BTreeMap::new();
        map.insert(
            "zoom".to_string(),
            KeyBinding {
                key: "key.keyboard.c".into(),
                modifiers: vec![],
            },
        );
        map.insert(
            "open_mod_menu".to_string(),
            KeyBinding {
                key: "key.keyboard.c".into(),
                modifiers: vec![],
            },
        );
        map.insert(
            "toggle_hud".to_string(),
            KeyBinding {
                key: "key.keyboard.unknown".into(),
                modifiers: vec![],
            },
        );
        let conflicts = find_key_conflicts(&map);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].actions.len(), 2);
    }
}
