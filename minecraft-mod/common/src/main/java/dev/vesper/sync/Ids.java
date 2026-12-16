package dev.vesper.sync;

import java.util.List;

/**
 * Well-known identifiers shared between the Rust launcher and the Java mods.
 *
 * <p>Mirrors {@code launcher/crates/core/src/ids.rs}. Never rename an id
 * without bumping the sync schema version and adding a migration.</p>
 */
public final class Ids {
    private Ids() {}

    /** HUD element ids (render targets for the HUD editor). */
    public static final class Hud {
        private Hud() {}

        public static final String FPS = "fps";
        public static final String PING = "ping";
        public static final String COORDS = "coords";
        public static final String COMPASS = "compass";
        public static final String CLOCK = "clock";
        public static final String PLAYTIME = "playtime";
        public static final String KEYSTROKES = "keystrokes";
        public static final String CPS = "cps";
        public static final String MODULES = "modules";
        public static final String POTIONS = "potions";
        public static final String ARMOR = "armor";
        public static final String ITEM_COUNTER = "item_counter";
        public static final String INVENTORY_PREVIEW = "inventory_preview";
        public static final String DIRECTION = "direction";
        public static final String SPEED = "speed";
        public static final String MEMORY = "memory";
        public static final String SERVER = "server";
        public static final String CROSSHAIR = "crosshair";

        /** Canonical order used by editors and defaults. */
        public static final List<String> ALL = List.of(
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
                CROSSHAIR
        );
    }

    /** Feature (module) ids that can be toggled in-game. */
    public static final class Feature {
        private Feature() {}

        public static final String ZOOM = "zoom";
        public static final String CPS = "cps";
        public static final String TOGGLE_SPRINT = "toggle_sprint";
        public static final String FULLBRIGHT = "fullbright";
        public static final String CLEAR_GLASS = "clear_glass";
    }

    /** Hotkey action ids. */
    public static final class Action {
        private Action() {}

        public static final String ZOOM = "zoom";
        public static final String TOGGLE_HUD = "toggle_hud";
        public static final String OPEN_MOD_MENU = "open_mod_menu";
        public static final String OPEN_HUD_EDITOR = "open_hud_editor";
        public static final String TOGGLE_SPRINT = "toggle_sprint";
        public static final String FULLBRIGHT = "fullbright";
    }

    /** Loader kinds. {@code snapshot}/{@code release} are MC channel kinds. */
    public static final class Loader {
        private Loader() {}

        public static final String VANILLA = "vanilla";
        public static final String FORGE = "forge";
        public static final String NEOFORGE = "neoforge";
        public static final String FABRIC = "fabric";
        public static final String QUILT = "quilt";
    }
}
