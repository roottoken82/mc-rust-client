package dev.vesper.sync;

import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * Canonical default hotkeys, HUD layout and feature states.
 *
 * <p>Mirrors {@code launcher/crates/profiles/src/defaults.rs}. The mod uses
 * these as its fallback so a fresh install behaves identically with or without
 * a launcher.</p>
 */
public final class Defaults {
    private Defaults() {}

    /** Default keybindings (action id -> binding). */
    public static Map<String, KeyBinding> defaultHotkeys() {
        Map<String, KeyBinding> m = new TreeMap<>();
        m.put(Ids.Action.ZOOM, new KeyBinding("key.keyboard.c", List.of()));
        m.put(Ids.Action.OPEN_MOD_MENU, new KeyBinding("key.keyboard.right.shift", List.of()));
        m.put(Ids.Action.TOGGLE_HUD, new KeyBinding("key.keyboard.h", List.of()));
        m.put(Ids.Action.OPEN_HUD_EDITOR, new KeyBinding("key.keyboard.o", List.of()));
        m.put(Ids.Action.TOGGLE_SPRINT, new KeyBinding("key.keyboard.r", List.of()));
        return m;
    }

    private static HudElement element(float x, float y, Anchor anchor) {
        return new HudElement(
                true, x, y, 1.0f, anchor, Rgba.DEFAULT.copy(), new Background()
        );
    }

    /** Default HUD layout (element id -> element). */
    public static Map<String, HudElement> defaultHud() {
        Map<String, HudElement> m = new TreeMap<>();
        m.put(Ids.Hud.FPS, element(0.02f, 0.02f, Anchor.TOP_LEFT));
        m.put(Ids.Hud.COORDS, element(0.02f, 0.07f, Anchor.TOP_LEFT));
        m.put(Ids.Hud.PING, element(0.02f, 0.12f, Anchor.TOP_LEFT));
        m.put(Ids.Hud.CPS, element(0.02f, 0.17f, Anchor.TOP_LEFT));
        m.put(Ids.Hud.CLOCK, element(0.98f, 0.02f, Anchor.TOP_RIGHT));
        m.put(Ids.Hud.MEMORY, element(0.98f, 0.07f, Anchor.TOP_RIGHT));
        m.put(Ids.Hud.SPEED, element(0.98f, 0.12f, Anchor.TOP_RIGHT));
        m.put(Ids.Hud.DIRECTION, element(0.5f, 0.02f, Anchor.CENTER));
        m.put(Ids.Hud.ARMOR, element(0.5f, 0.5f, Anchor.CENTER));
        m.put(Ids.Hud.POTIONS, element(0.98f, 0.5f, Anchor.CENTER));
        return m;
    }

    /** Default feature states (feature id -> state). */
    public static Map<String, FeatureState> defaultFeatures() {
        Map<String, FeatureState> m = new TreeMap<>();
        m.put(Ids.Feature.ZOOM, new FeatureState(true, new com.google.gson.JsonObject()));
        m.put(Ids.Feature.CPS, new FeatureState(true, new com.google.gson.JsonObject()));
        return m;
    }

    /** A complete default payload, used when creating a new profile. */
    public static SyncPayload defaultPayload() {
        return defaultPayload(Writer.LAUNCHER);
    }

    public static SyncPayload defaultPayload(Writer writer) {
        SyncPayload p = SyncPayload.newPayload(writer);
        p.hotkeys = defaultHotkeys();
        p.hud = defaultHud();
        p.features = defaultFeatures();
        p.normalize();
        return p;
    }

    /**
     * Fill a payload's missing sections with defaults (used after merges where
     * a section was absent entirely).
     */
    public static SyncPayload withDefaults(SyncPayload payload) {
        SyncPayload p = payload == null ? new SyncPayload() : payload.copy();
        if (p.hotkeys == null || p.hotkeys.isEmpty()) {
            p.hotkeys = defaultHotkeys();
        }
        if (p.hud == null || p.hud.isEmpty()) {
            p.hud = defaultHud();
        }
        p.normalize();
        return p;
    }
}
