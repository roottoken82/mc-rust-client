//! Profile import/export as a versioned JSON bundle.

use std::path::Path;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vesper_core::model::Profile;

use crate::error::{ProfilesError, Result};

pub const FORMAT: &str = "vesper-profile";
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileBundle {
    pub format: String,
    pub version: u32,
    pub profile: Profile,
}

impl ProfileBundle {
    pub fn new(profile: Profile) -> Self {
        Self {
            format: FORMAT.to_string(),
            version: VERSION,
            profile,
        }
    }
}

/// Serialize a profile to a JSON string (for export).
pub fn export_string(profile: &Profile) -> Result<String> {
    Ok(serde_json::to_string_pretty(&ProfileBundle::new(
        profile.clone(),
    ))?)
}

/// Parse a profile from a JSON string (for import). Reassigns identity fields
/// so an imported profile never collides with an existing one.
pub fn import_string(json: &str) -> Result<Profile> {
    let bundle: ProfileBundle = serde_json::from_str(json)?;
    if bundle.format != FORMAT || bundle.version > VERSION {
        return Err(ProfilesError::InvalidName(format!(
            "unsupported profile bundle (format={}, version={})",
            bundle.format, bundle.version
        )));
    }
    let mut p = bundle.profile;
    p.id = Uuid::new_v4();
    p.instance_dir = format!("profile-{}", p.id);
    p.created_at = Utc::now();
    p.last_played = None;
    p.locked = false;
    Ok(p)
}

/// Write a profile bundle to a file.
pub fn export_to_file(profile: &Profile, path: &Path) -> Result<()> {
    let json = export_string(profile)?;
    std::fs::write(path, json).map_err(|source| ProfilesError::Io {
        path: path.display().to_string(),
        source,
    })
}

/// Read and parse a profile bundle from a file.
pub fn import_from_file(path: &Path) -> Result<Profile> {
    let json = std::fs::read_to_string(path).map_err(|source| ProfilesError::Io {
        path: path.display().to_string(),
        source,
    })?;
    import_string(&json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vesper_core::model::{LoaderConfig, LoaderKind};

    #[test]
    fn export_import_roundtrip_reassigns_identity() {
        let mut p = Profile::new(
            "Export Me",
            "1.21.4",
            LoaderConfig {
                kind: LoaderKind::Forge,
                version: Some("1".into()),
            },
        );
        p.memory_mb = 6144;
        let original_id = p.id;
        let json = export_string(&p).unwrap();
        let imported = import_string(&json).unwrap();
        assert_eq!(imported.name, "Export Me");
        assert_eq!(imported.memory_mb, 6144);
        assert_eq!(imported.loader.kind, LoaderKind::Forge);
        // identity reassigned
        assert_ne!(imported.id, original_id);
        assert_ne!(imported.instance_dir, format!("profile-{original_id}"));
        assert!(imported.last_played.is_none());
    }

    #[test]
    fn rejects_unknown_format() {
        let bad = r#"{"format":"nope","version":1,"profile":{}}"#;
        assert!(import_string(bad).is_err());
    }
}
