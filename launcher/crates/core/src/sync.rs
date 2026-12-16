//! The versioned Rust⇄Java settings contract.
//!
//! A single JSON file per instance (`vesper-sync.json`) is the exchange point.
//! Both sides write it atomically (temp file + rename) and merge by the rules
//! in [`merge`]. The well-known keys live in [`crate::ids`].
//!
//! Mirror: `minecraft-mod/common/.../dev/vesper/sync/` — keep in lockstep.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{CoreError, Result};

/// Current on-disk schema version. Bump on any breaking change and add a
/// migration for the previous version on both sides.
pub const SCHEMA_VERSION: u32 = 1;

/// File name inside the instance (game) directory.
pub const SYNC_FILE_NAME: &str = "vesper-sync.json";

/// Who last wrote the file. Drives merge direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Writer {
    #[default]
    Launcher,
    Mod,
}

impl<'de> Deserialize<'de> for Writer {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = Option::<String>::deserialize(deserializer)?;
        let value = raw
            .as_deref()
            .map(|value| value.trim().to_ascii_lowercase());
        Ok(match value.as_deref() {
            Some("mod") => Writer::Mod,
            Some("launcher") => Writer::Launcher,
            _ => Writer::default(),
        })
    }
}

/// Normalized color, each channel in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            r: Option<f32>,
            g: Option<f32>,
            b: Option<f32>,
            a: Option<f32>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let default = Rgba::default();
        Ok(Rgba {
            r: repr.r.unwrap_or(default.r),
            g: repr.g.unwrap_or(default.g),
            b: repr.b.unwrap_or(default.b),
            a: repr.a.unwrap_or(default.a),
        })
    }
}

impl Rgba {
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

impl Default for Rgba {
    fn default() -> Self {
        Self::rgba(0.94, 0.96, 0.98, 1.0)
    }
}

/// HUD element background/box styling.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Background {
    pub enabled: bool,
    pub color: Rgba,
    /// Corner radius in logical pixels.
    pub radius: f32,
    /// Draw a 1px border in the element color.
    pub border: bool,
}

impl Background {
    pub fn normalize(&mut self) {
        if self.radius.is_nan() || self.radius < 0.0 {
            self.radius = 0.0;
        }
    }
}

impl<'de> Deserialize<'de> for Background {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            enabled: Option<bool>,
            color: Option<Rgba>,
            radius: Option<f32>,
            border: Option<bool>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let default = Background::default();
        let mut out = Background {
            enabled: repr.enabled.unwrap_or(default.enabled),
            color: repr.color.unwrap_or(default.color),
            radius: repr.radius.unwrap_or(default.radius),
            border: repr.border.unwrap_or(default.border),
        };
        out.normalize();
        Ok(out)
    }
}

impl Default for Background {
    fn default() -> Self {
        Self {
            enabled: false,
            color: Rgba::rgba(0.10, 0.11, 0.15, 0.55),
            radius: 4.0,
            border: false,
        }
    }
}

/// Where a HUD element anchors its normalized position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

impl<'de> Deserialize<'de> for Anchor {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = Option::<String>::deserialize(deserializer)?;
        let value = raw
            .as_deref()
            .map(|value| value.trim().to_ascii_lowercase());
        Ok(match value.as_deref() {
            Some("top_right") => Anchor::TopRight,
            Some("bottom_left") => Anchor::BottomLeft,
            Some("bottom_right") => Anchor::BottomRight,
            Some("center") => Anchor::Center,
            _ => Anchor::default(),
        })
    }
}

/// A single HUD element: position, scale and styling. `x`/`y` are normalized
/// screen coordinates (`0.0..=1.0`) relative to `anchor`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HudElement {
    pub enabled: bool,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub anchor: Anchor,
    pub color: Rgba,
    pub background: Background,
}

impl HudElement {
    pub fn normalize(&mut self) {
        if self.x.is_nan() {
            self.x = 0.0;
        }
        if self.y.is_nan() {
            self.y = 0.0;
        }
        self.x = self.x.clamp(0.0, 1.0);
        self.y = self.y.clamp(0.0, 1.0);
        if self.scale.is_nan() || self.scale <= 0.0 {
            self.scale = 1.0;
        }
        self.background.normalize();
    }
}

impl<'de> Deserialize<'de> for HudElement {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            enabled: Option<bool>,
            x: Option<f32>,
            y: Option<f32>,
            scale: Option<f32>,
            anchor: Option<Anchor>,
            color: Option<Rgba>,
            background: Option<Background>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let default = HudElement::default();
        let mut out = HudElement {
            enabled: repr.enabled.unwrap_or(default.enabled),
            x: repr.x.unwrap_or(default.x),
            y: repr.y.unwrap_or(default.y),
            scale: repr.scale.unwrap_or(default.scale),
            anchor: repr.anchor.unwrap_or(default.anchor),
            color: repr.color.unwrap_or(default.color),
            background: repr.background.unwrap_or(default.background),
        };
        out.normalize();
        Ok(out)
    }
}

impl Default for HudElement {
    fn default() -> Self {
        Self {
            enabled: true,
            x: 0.02,
            y: 0.02,
            scale: 1.0,
            anchor: Anchor::TopLeft,
            color: Rgba::default(),
            background: Background::default(),
        }
    }
}

/// A keybinding: a Minecraft key identifier plus optional modifiers.
/// The `key` is a stable id, e.g. `"key.keyboard.c"`, `"key.mouse.left"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyBinding {
    pub key: String,
    pub modifiers: Vec<String>,
}

impl KeyBinding {
    pub fn normalize(&mut self) {
        if self.key.trim().is_empty() {
            self.key = "key.keyboard.unknown".to_string();
        }
    }
}

impl<'de> Deserialize<'de> for KeyBinding {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            key: Option<String>,
            modifiers: Option<Vec<String>>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let default = KeyBinding::default();
        let mut out = KeyBinding {
            key: repr.key.unwrap_or(default.key),
            modifiers: repr.modifiers.unwrap_or(default.modifiers),
        };
        out.normalize();
        Ok(out)
    }
}

impl Default for KeyBinding {
    fn default() -> Self {
        Self {
            key: "key.keyboard.unknown".to_string(),
            modifiers: Vec::new(),
        }
    }
}

/// A togglable feature and its free-form settings payload.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FeatureState {
    pub enabled: bool,
    pub settings: serde_json::Value,
}

impl FeatureState {
    pub fn normalize(&mut self) {
        if self.settings.is_null() {
            self.settings = serde_json::Value::Object(Default::default());
        }
    }
}

impl<'de> Deserialize<'de> for FeatureState {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            enabled: Option<bool>,
            settings: Option<serde_json::Value>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let default = FeatureState::default();
        let mut out = FeatureState {
            enabled: repr.enabled.unwrap_or(default.enabled),
            settings: repr.settings.unwrap_or(default.settings),
        };
        out.normalize();
        Ok(out)
    }
}

impl Default for FeatureState {
    fn default() -> Self {
        Self {
            enabled: false,
            settings: serde_json::Value::Object(Default::default()),
        }
    }
}

/// Graphics settings applied by the mod / pushed by the launcher.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GraphicsSettings {
    pub fps_limit: u32,
    pub vsync: bool,
    /// `0.5..=1.0` render-distance multiplier the mod clamps toward.
    pub render_distance_multiplier: f32,
}

impl GraphicsSettings {
    pub fn normalize(&mut self) {
        if self.render_distance_multiplier.is_nan() {
            self.render_distance_multiplier = 1.0;
        }
        self.render_distance_multiplier = self.render_distance_multiplier.clamp(0.5, 1.0);
    }
}

impl<'de> Deserialize<'de> for GraphicsSettings {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            fps_limit: Option<f64>,
            vsync: Option<bool>,
            render_distance_multiplier: Option<f32>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let default = GraphicsSettings::default();
        let fps_limit = match repr.fps_limit {
            Some(value) if value.is_finite() && value > 0.0 => {
                value.min(u32::MAX as f64) as u32
            }
            Some(_) => 0,
            None => default.fps_limit,
        };
        let mut out = GraphicsSettings {
            fps_limit,
            vsync: repr.vsync.unwrap_or(default.vsync),
            render_distance_multiplier: repr
                .render_distance_multiplier
                .unwrap_or(default.render_distance_multiplier),
        };
        out.normalize();
        Ok(out)
    }
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            fps_limit: 120,
            vsync: true,
            render_distance_multiplier: 1.0,
        }
    }
}

/// Theme colors (hex strings, `#rrggbb`). Kept as strings so the Java side can
/// render them directly without parsing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThemeSettings {
    pub background: String,
    pub surface: String,
    pub primary: String,
    pub accent: String,
    pub text: String,
    pub text_secondary: String,
}

impl<'de> Deserialize<'de> for ThemeSettings {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            background: Option<String>,
            surface: Option<String>,
            primary: Option<String>,
            accent: Option<String>,
            text: Option<String>,
            text_secondary: Option<String>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let default = ThemeSettings::default();
        Ok(ThemeSettings {
            background: repr.background.unwrap_or(default.background),
            surface: repr.surface.unwrap_or(default.surface),
            primary: repr.primary.unwrap_or(default.primary),
            accent: repr.accent.unwrap_or(default.accent),
            text: repr.text.unwrap_or(default.text),
            text_secondary: repr.text_secondary.unwrap_or(default.text_secondary),
        })
    }
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            background: "#10121B".to_string(),
            surface: "#191D2B".to_string(),
            primary: "#8B5CF6".to_string(),
            accent: "#22D3EE".to_string(),
            text: "#F1F5F9".to_string(),
            text_secondary: "#94A3B8".to_string(),
        }
    }
}

/// The full exchange payload. Writers always emit a complete document.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SyncPayload {
    pub schema_version: u32,
    pub written_by: Writer,
    /// RFC 3339 timestamp of the last write.
    pub updated_at: String,
    /// action id → binding.
    pub hotkeys: BTreeMap<String, KeyBinding>,
    /// hud element id → element.
    pub hud: BTreeMap<String, HudElement>,
    /// feature id → state.
    pub features: BTreeMap<String, FeatureState>,
    pub graphics: GraphicsSettings,
    pub theme: ThemeSettings,
}

impl<'de> Deserialize<'de> for SyncPayload {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            schema_version: Option<i64>,
            written_by: Option<Writer>,
            updated_at: Option<String>,
            hotkeys: Option<BTreeMap<String, Option<KeyBinding>>>,
            hud: Option<BTreeMap<String, Option<HudElement>>>,
            features: Option<BTreeMap<String, Option<FeatureState>>>,
            graphics: Option<GraphicsSettings>,
            theme: Option<ThemeSettings>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let default = SyncPayload::new(Writer::Launcher);
        let mut out = SyncPayload {
            schema_version: repr
                .schema_version
                .map(|value| value.clamp(0, u32::MAX as i64) as u32)
                .unwrap_or(default.schema_version),
            written_by: repr.written_by.unwrap_or(default.written_by),
            updated_at: repr.updated_at.unwrap_or(default.updated_at),
            hotkeys: repr
                .hotkeys
                .unwrap_or_default()
                .into_iter()
                .map(|(key, value)| (key, value.unwrap_or_default()))
                .collect(),
            hud: repr
                .hud
                .unwrap_or_default()
                .into_iter()
                .map(|(key, value)| (key, value.unwrap_or_default()))
                .collect(),
            features: repr
                .features
                .unwrap_or_default()
                .into_iter()
                .map(|(key, value)| (key, value.unwrap_or_default()))
                .collect(),
            graphics: repr.graphics.unwrap_or_default(),
            theme: repr.theme.unwrap_or_default(),
        };
        out.normalize();
        Ok(out)
    }
}

impl SyncPayload {
    /// Repair missing or out-of-range fields to match the Java mirror's `normalize()`.
    pub fn normalize(&mut self) {
        if self.schema_version == 0 {
            self.schema_version = SCHEMA_VERSION;
        }
        if self.updated_at.trim().is_empty() {
            self.updated_at = now_rfc3339();
        }
        for binding in self.hotkeys.values_mut() {
            binding.normalize();
        }
        for element in self.hud.values_mut() {
            element.normalize();
        }
        for feature in self.features.values_mut() {
            feature.normalize();
        }
        self.graphics.normalize();
    }
    /// A fresh payload with default theme/graphics, no hotkeys/hud/features.
    pub fn new(writer: Writer) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            written_by: writer,
            updated_at: now_rfc3339(),
            hotkeys: BTreeMap::new(),
            hud: BTreeMap::new(),
            features: BTreeMap::new(),
            graphics: GraphicsSettings::default(),
            theme: ThemeSettings::default(),
        }
    }

    /// Timestamp as a parsed instant, if valid.
    pub fn updated_at_instant(&self) -> Result<DateTime<Utc>> {
        DateTime::parse_from_rfc3339(&self.updated_at)
            .map(|t| t.with_timezone(&Utc))
            .map_err(|_| CoreError::InvalidTimestamp(self.updated_at.clone()))
    }
}

impl Default for SyncPayload {
    fn default() -> Self {
        Self::new(Writer::Launcher)
    }
}

/// RFC 3339 UTC timestamp for `now`.
pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

/// Merge `incoming` over `base`.
///
/// Map fields merge per key (`incoming` wins on key collisions, `base` keeps
/// keys absent from `incoming`). Scalar fields and `written_by`/`updated_at`
/// come from `incoming`. The caller decides which side is "incoming" based on
/// timestamps — this function is deliberately direction-agnostic and is
/// mirrored 1:1 by the Java side.
pub fn merge(base: &SyncPayload, incoming: &SyncPayload) -> SyncPayload {
    let mut base = base.clone();
    base.normalize();
    let mut out = incoming.clone();
    out.normalize();
    let hotkeys = merge_map(&base.hotkeys, &out.hotkeys);
    let hud = merge_map(&base.hud, &out.hud);
    let features = merge_map(&base.features, &out.features);
    out.hotkeys = hotkeys;
    out.hud = hud;
    out.features = features;
    out.normalize();
    out
}

fn merge_map<K: Ord + Clone, V: Clone>(
    base: &BTreeMap<K, V>,
    incoming: &BTreeMap<K, V>,
) -> BTreeMap<K, V> {
    let mut out = base.clone();
    for (k, v) in incoming {
        out.insert(k.clone(), v.clone());
    }
    out
}

/// Load a payload from disk. Returns `Ok(None)` if the file does not exist.
pub fn load(path: &Path) -> Result<Option<SyncPayload>> {
    match std::fs::read(path) {
        Ok(bytes) => {
            let mut payload: SyncPayload = serde_json::from_slice(&bytes)?;
            payload.normalize();
            if payload.schema_version > SCHEMA_VERSION {
                return Err(CoreError::UnsupportedSchema {
                    found: payload.schema_version,
                    supported: SCHEMA_VERSION,
                });
            }
            // Future: migrate older schema versions here.
            Ok(Some(payload))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(CoreError::Io {
            path: path.display().to_string(),
            source,
        }),
    }
}

/// Atomically write a payload to disk (temp file in the same dir + rename).
pub fn save(path: &Path, payload: &SyncPayload) -> Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir).map_err(|source| CoreError::Io {
        path: dir.display().to_string(),
        source,
    })?;

    let tmp = dir.join(format!(".{}.tmp-{}", SYNC_FILE_NAME, std::process::id()));
    let mut normalized = payload.clone();
    normalized.normalize();
    let bytes = serde_json::to_vec_pretty(&normalized)?;
    std::fs::write(&tmp, bytes).map_err(|source| CoreError::Io {
        path: tmp.display().to_string(),
        source,
    })?;
    std::fs::rename(&tmp, path).map_err(|source| CoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_prefers_incoming_and_keeps_base_only_keys() {
        let mut base = SyncPayload::new(Writer::Launcher);
        base.hotkeys.insert(
            "zoom".into(),
            KeyBinding {
                key: "key.keyboard.c".into(),
                modifiers: vec![],
            },
        );
        base.hud.insert("fps".into(), HudElement::default());

        let mut incoming = SyncPayload::new(Writer::Mod);
        incoming.hotkeys.insert(
            "zoom".into(),
            KeyBinding {
                key: "key.keyboard.v".into(),
                modifiers: vec!["ctrl".into()],
            },
        );
        incoming.features.insert(
            "zoom".into(),
            FeatureState {
                enabled: true,
                settings: Default::default(),
            },
        );

        let merged = merge(&base, &incoming);
        assert_eq!(merged.hotkeys["zoom"].key, "key.keyboard.v");
        assert!(
            merged.hotkeys["zoom"]
                .modifiers
                .contains(&"ctrl".to_string())
        );
        // base-only hud key retained
        assert!(merged.hud.contains_key("fps"));
        // incoming-only feature present
        assert!(merged.features["zoom"].enabled);
        assert_eq!(merged.written_by, Writer::Mod);
    }

    #[test]
    fn roundtrip_through_json_preserves_data() {
        let mut p = SyncPayload::new(Writer::Launcher);
        p.hotkeys.insert("zoom".into(), KeyBinding::default());
        p.hud.insert("fps".into(), HudElement::default());
        p.features.insert(
            "cps".into(),
            FeatureState {
                enabled: true,
                settings: serde_json::json!({"scale": 1.5}),
            },
        );
        let json = serde_json::to_vec(&p).unwrap();
        let back: SyncPayload = serde_json::from_slice(&json).unwrap();
        assert_eq!(p, back);
        assert_eq!(back.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn save_and_load_are_inverse() {
        let dir = std::env::temp_dir().join(format!("vesper-sync-{}", std::process::id()));
        let path = dir.join(SYNC_FILE_NAME);
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = SyncPayload::new(Writer::Mod);
        p.hud.insert("ping".into(), HudElement::default());
        save(&path, &p).unwrap();
        let loaded = load(&path).unwrap().unwrap();
        assert_eq!(loaded, p);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_is_none() {
        let path = std::env::temp_dir().join(format!("vesper-missing-{}.json", std::process::id()));
        assert!(load(&path).unwrap().is_none());
    }

    #[test]
    fn load_normalizes_and_tolerates_unknown_enum_and_null_map_values() {
        let dir = std::env::temp_dir().join(format!("vesper-sync-tolerant-{}", std::process::id()));
        let path = dir.join(SYNC_FILE_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &path,
            r#"{
                "schema_version": 1,
                "written_by": "future_writer",
                "updated_at": "2025-01-01T00:00:00Z",
                "hotkeys": {
                    "zoom": null,
                    "blank": {"key": "   ", "modifiers": null}
                },
                "hud": {
                    "fps": {
                        "x": -2.0,
                        "y": 3.0,
                        "scale": 0.0,
                        "anchor": "unknown_anchor",
                        "color": null,
                        "background": null
                    },
                    "broken": null
                },
                "features": {"cps": null},
                "graphics": {
                    "fps_limit": -5,
                    "vsync": true,
                    "render_distance_multiplier": 4.0
                },
                "theme": {"accent": null}
            }"#,
        )
        .unwrap();

        let payload = load(&path).unwrap().unwrap();
        assert_eq!(payload.written_by, Writer::Launcher);
        assert_eq!(payload.hotkeys["zoom"], KeyBinding::default());
        assert_eq!(payload.hotkeys["blank"].key, "key.keyboard.unknown");
        assert!(payload.hotkeys["blank"].modifiers.is_empty());
        let fps = &payload.hud["fps"];
        assert_eq!(fps.x, 0.0);
        assert_eq!(fps.y, 1.0);
        assert_eq!(fps.scale, 1.0);
        assert_eq!(fps.anchor, Anchor::TopLeft);
        assert_eq!(fps.color, Rgba::default());
        assert_eq!(fps.background, Background::default());
        assert_eq!(payload.hud["broken"], HudElement::default());
        assert_eq!(payload.features["cps"], FeatureState::default());
        assert_eq!(payload.graphics.fps_limit, 0);
        assert_eq!(payload.graphics.render_distance_multiplier, 1.0);
        assert_eq!(payload.theme.accent, "#22D3EE");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge_clamps_out_of_range_values() {
        let base = SyncPayload::new(Writer::Launcher);
        let mut incoming = SyncPayload::new(Writer::Mod);
        incoming.hud.insert(
            "fps".into(),
            HudElement {
                x: 9.0,
                y: -9.0,
                scale: 0.0,
                ..HudElement::default()
            },
        );
        incoming.graphics.render_distance_multiplier = 0.1;
        let merged = merge(&base, &incoming);
        let fps = &merged.hud["fps"];
        assert_eq!(fps.x, 1.0);
        assert_eq!(fps.y, 0.0);
        assert_eq!(fps.scale, 1.0);
        assert_eq!(merged.graphics.render_distance_multiplier, 0.5);
        assert_eq!(incoming.hud["fps"].x, 9.0);
    }

    #[test]
    fn rejects_future_schema() {
        let mut p = SyncPayload::new(Writer::Launcher);
        p.schema_version = SCHEMA_VERSION + 99;
        let dir = std::env::temp_dir().join(format!("vesper-future-{}", std::process::id()));
        let path = dir.join(SYNC_FILE_NAME);
        save(&path, &p).unwrap();
        assert!(load(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
