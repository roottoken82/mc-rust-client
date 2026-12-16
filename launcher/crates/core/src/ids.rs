//! Well-known identifiers shared between the Rust launcher and the Java mods.
//!
//! These strings are part of the cross-language contract. They are mirrored in
//! `minecraft-mod/common`. Never rename an id without bumping the sync schema
//! version and adding a migration.

/// HUD element ids (render targets for the HUD editor).
pub mod hud {
    pub const FPS: &str = "fps";
    pub const PING: &str = "ping";
    pub const COORDS: &str = "coords";
    pub const COMPASS: &str = "compass";
    pub const CLOCK: &str = "clock";
    pub const PLAYTIME: &str = "playtime";
    pub const KEYSTROKES: &str = "keystrokes";
    pub const CPS: &str = "cps";
    pub const MODULES: &str = "modules";
    pub const POTIONS: &str = "potions";
    pub const ARMOR: &str = "armor";
    pub const ITEM_COUNTER: &str = "item_counter";
    pub const INVENTORY_PREVIEW: &str = "inventory_preview";
    pub const DIRECTION: &str = "direction";
    pub const SPEED: &str = "speed";
    pub const MEMORY: &str = "memory";
    pub const SERVER: &str = "server";
    pub const CROSSHAIR: &str = "crosshair";

    /// Canonical order used by editors and defaults.
    pub const ALL: &[&str] = &[
        FPS,
        PING,
        COORDS,
        COMPASS,
        CLOCK,
        PLAYTIME,
        KEYSTROKES,
        CPS,
        MODULES,
        POTIONS,
        ARMOR,
        ITEM_COUNTER,
        INVENTORY_PREVIEW,
        DIRECTION,
        SPEED,
        MEMORY,
        SERVER,
        CROSSHAIR,
    ];
}

/// Feature (module) ids that can be toggled in-game.
pub mod feature {
    pub const ZOOM: &str = "zoom";
    pub const CPS: &str = "cps";
    pub const TOGGLE_SPRINT: &str = "toggle_sprint";
    pub const FULLBRIGHT: &str = "fullbright";
    pub const CLEAR_GLASS: &str = "clear_glass";
}

/// Hotkey action ids.
pub mod action {
    pub const ZOOM: &str = "zoom";
    pub const TOGGLE_HUD: &str = "toggle_hud";
    pub const OPEN_MOD_MENU: &str = "open_mod_menu";
    pub const OPEN_HUD_EDITOR: &str = "open_hud_editor";
    pub const TOGGLE_SPRINT: &str = "toggle_sprint";
    pub const FULLBRIGHT: &str = "fullbright";
}

/// Loader kinds. `snapshot`/`release` are Minecraft channel kinds, separate.
pub mod loader {
    pub const VANILLA: &str = "vanilla";
    pub const FORGE: &str = "forge";
    pub const NEOFORGE: &str = "neoforge";
    pub const FABRIC: &str = "fabric";
    pub const QUILT: &str = "quilt";
}
