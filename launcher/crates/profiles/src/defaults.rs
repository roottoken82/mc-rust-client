//! Canonical default hotkeys, HUD layout and feature states.
//!
//! These are the product defaults. The Java mod mirrors the same values as its
//! fallback so a fresh install behaves identically with or without a launcher.
//! Kept in sync manually; changing these does not require a schema bump.

use std::collections::BTreeMap;

use vesper_core::ids::{action, hud};
use vesper_core::sync::{Anchor, FeatureState, HudElement, KeyBinding, Rgba, SyncPayload, Writer};

/// Default keybindings (action id → binding).
pub fn default_hotkeys() -> BTreeMap<String, KeyBinding> {
    let mut m = BTreeMap::new();
    m.insert(
        action::ZOOM.into(),
        KeyBinding {
            key: "key.keyboard.c".into(),
            modifiers: vec![],
        },
    );
    m.insert(
        action::OPEN_MOD_MENU.into(),
        KeyBinding {
            key: "key.keyboard.right.shift".into(),
            modifiers: vec![],
        },
    );
    m.insert(
        action::TOGGLE_HUD.into(),
        KeyBinding {
            key: "key.keyboard.h".into(),
            modifiers: vec![],
        },
    );
    m.insert(
        action::OPEN_HUD_EDITOR.into(),
        KeyBinding {
            key: "key.keyboard.o".into(),
            modifiers: vec![],
        },
    );
    m.insert(
        action::TOGGLE_SPRINT.into(),
        KeyBinding {
            key: "key.keyboard.r".into(),
            modifiers: vec![],
        },
    );
    m
}

fn element(x: f32, y: f32, anchor: Anchor) -> HudElement {
    HudElement {
        enabled: true,
        x,
        y,
        scale: 1.0,
        anchor,
        color: Rgba::default(),
        background: Default::default(),
    }
}

/// Default HUD layout (element id → element).
pub fn default_hud() -> BTreeMap<String, HudElement> {
    let mut m = BTreeMap::new();
    m.insert(hud::FPS.into(), element(0.02, 0.02, Anchor::TopLeft));
    m.insert(hud::COORDS.into(), element(0.02, 0.07, Anchor::TopLeft));
    m.insert(hud::PING.into(), element(0.02, 0.12, Anchor::TopLeft));
    m.insert(hud::CPS.into(), element(0.02, 0.17, Anchor::TopLeft));
    m.insert(hud::CLOCK.into(), element(0.98, 0.02, Anchor::TopRight));
    m.insert(hud::MEMORY.into(), element(0.98, 0.07, Anchor::TopRight));
    m.insert(hud::SPEED.into(), element(0.98, 0.12, Anchor::TopRight));
    m.insert(hud::DIRECTION.into(), element(0.5, 0.02, Anchor::Center));
    m.insert(hud::ARMOR.into(), element(0.5, 0.5, Anchor::Center));
    m.insert(hud::POTIONS.into(), element(0.98, 0.5, Anchor::Center));
    m
}

/// Default feature states (feature id → state).
pub fn default_features() -> BTreeMap<String, FeatureState> {
    let mut m = BTreeMap::new();
    m.insert(
        vesper_core::ids::feature::ZOOM.into(),
        FeatureState {
            enabled: true,
            settings: Default::default(),
        },
    );
    m.insert(
        vesper_core::ids::feature::CPS.into(),
        FeatureState {
            enabled: true,
            settings: Default::default(),
        },
    );
    m
}

/// A complete default payload, used when creating a new profile.
pub fn default_payload() -> SyncPayload {
    let mut p = SyncPayload::new(Writer::Launcher);
    p.hotkeys = default_hotkeys();
    p.hud = default_hud();
    p.features = default_features();
    p
}

/// Fill a payload's missing sections with defaults (used after merges where a
/// section was absent entirely).
pub fn with_defaults(mut payload: SyncPayload) -> SyncPayload {
    if payload.hotkeys.is_empty() {
        payload.hotkeys = default_hotkeys();
    }
    if payload.hud.is_empty() {
        payload.hud = default_hud();
    }
    payload
}
