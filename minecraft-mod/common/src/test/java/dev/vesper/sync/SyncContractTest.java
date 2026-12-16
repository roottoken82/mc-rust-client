package dev.vesper.sync;

import static org.junit.jupiter.api.Assertions.*;

import com.google.gson.JsonObject;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import dev.vesper.keybind.KeyConflictDetector;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class SyncContractTest {
    @Test
    void wellKnownIdsMatchLauncherContract() {
        assertEquals("fps", Ids.Hud.FPS);
        assertEquals("coords", Ids.Hud.COORDS);
        assertEquals("ping", Ids.Hud.PING);
        assertEquals("cps", Ids.Hud.CPS);
        assertEquals("clock", Ids.Hud.CLOCK);
        assertEquals("memory", Ids.Hud.MEMORY);
        assertEquals(18, Ids.Hud.ALL.size());
        assertEquals(Ids.Hud.FPS, Ids.Hud.ALL.get(0));
        assertEquals(Ids.Hud.CROSSHAIR, Ids.Hud.ALL.get(17));

        assertEquals("zoom", Ids.Feature.ZOOM);
        assertEquals("cps", Ids.Feature.CPS);
        assertEquals("toggle_sprint", Ids.Feature.TOGGLE_SPRINT);
        assertEquals("fullbright", Ids.Feature.FULLBRIGHT);
        assertEquals("clear_glass", Ids.Feature.CLEAR_GLASS);

        assertEquals("zoom", Ids.Action.ZOOM);
        assertEquals("toggle_hud", Ids.Action.TOGGLE_HUD);
        assertEquals("open_mod_menu", Ids.Action.OPEN_MOD_MENU);
        assertEquals("open_hud_editor", Ids.Action.OPEN_HUD_EDITOR);
        assertEquals("toggle_sprint", Ids.Action.TOGGLE_SPRINT);
        assertEquals("fullbright", Ids.Action.FULLBRIGHT);

        assertEquals("fabric", Ids.Loader.FABRIC);
        assertEquals("forge", Ids.Loader.FORGE);
        assertEquals("neoforge", Ids.Loader.NEOFORGE);
    }

    @Test
    void defaultsMatchLauncherDefaults() {
        Map<String, KeyBinding> hotkeys = Defaults.defaultHotkeys();
        assertEquals("key.keyboard.c", hotkeys.get(Ids.Action.ZOOM).key);
        assertTrue(hotkeys.get(Ids.Action.ZOOM).modifiers.isEmpty());
        assertEquals("key.keyboard.right.shift", hotkeys.get(Ids.Action.OPEN_MOD_MENU).key);
        assertEquals("key.keyboard.h", hotkeys.get(Ids.Action.TOGGLE_HUD).key);
        assertEquals("key.keyboard.o", hotkeys.get(Ids.Action.OPEN_HUD_EDITOR).key);
        assertEquals("key.keyboard.r", hotkeys.get(Ids.Action.TOGGLE_SPRINT).key);
        assertNull(hotkeys.get(Ids.Action.FULLBRIGHT));

        Map<String, HudElement> hud = Defaults.defaultHud();
        assertEquals(10, hud.size());
        HudElement fps = hud.get(Ids.Hud.FPS);
        assertEquals(0.02f, fps.x, 1e-6f);
        assertEquals(0.02f, fps.y, 1e-6f);
        assertEquals(Anchor.TOP_LEFT, fps.anchor);
        assertEquals(1.0f, fps.scale, 1e-6f);
        HudElement clock = hud.get(Ids.Hud.CLOCK);
        assertEquals(0.98f, clock.x, 1e-6f);
        assertEquals(0.02f, clock.y, 1e-6f);
        assertEquals(Anchor.TOP_RIGHT, clock.anchor);
        assertEquals(Anchor.CENTER, hud.get(Ids.Hud.ARMOR).anchor);

        Map<String, FeatureState> features = Defaults.defaultFeatures();
        assertTrue(features.get(Ids.Feature.ZOOM).enabled);
        assertTrue(features.get(Ids.Feature.CPS).enabled);
        assertNull(features.get(Ids.Feature.FULLBRIGHT));

        SyncPayload p = Defaults.defaultPayload();
        assertEquals(SyncPayload.SCHEMA_VERSION, p.schemaVersion);
        assertEquals(Writer.LAUNCHER, p.writtenBy);
        assertEquals(Presets.classic(), p.theme);
        assertEquals(new GraphicsSettings(), p.graphics);
    }

    @Test
    void jsonFieldNamesAndEnumEncodingMatchContract() {
        SyncPayload p = Defaults.defaultPayload(Writer.MOD);
        String json = SyncFile.toJson(p);
        assertTrue(json.contains("\"schema_version\": 1"));
        assertTrue(json.contains("\"written_by\": \"mod\""));
        assertTrue(json.contains("\"updated_at\""));
        assertTrue(json.contains("\"anchor\": \"top_left\""));
        assertTrue(json.contains("\"fps_limit\": 120"));
        assertTrue(json.contains("\"vsync\": true"));
        assertTrue(json.contains("\"render_distance_multiplier\": 1.0"));
        assertTrue(json.contains("\"text_secondary\": \"#A1A1AA\""));
        assertTrue(json.contains("\"background\": \"#000000\""));
        assertTrue(json.contains("\"sidebar\": \"#0B0B0D\""));
        assertTrue(json.contains("\"card\": \"#141416\""));
        assertTrue(json.contains("\"elevated\": \"#1E1E22\""));
        assertTrue(json.contains("\"accent_start\": \"#F01425\""));
        assertTrue(json.contains("\"accent_end\": \"#FF7A18\""));
        assertTrue(json.contains("\"preset\": \"classic\""));
        assertTrue(json.contains("\"hotkeys\""));
        assertTrue(json.contains("\"hud\""));
        assertTrue(json.contains("\"features\""));
    }

    @Test
    void roundtripThroughJsonPreservesData() {
        SyncPayload p = Defaults.defaultPayload(Writer.LAUNCHER);
        p.hotkeys.put("custom", new KeyBinding("key.keyboard.v", List.of("ctrl", "shift")));
        JsonObject settings = new JsonObject();
        settings.addProperty("scale", 1.5f);
        p.features.put("cps", new FeatureState(true, settings));
        p.hud.get(Ids.Hud.FPS).background.enabled = true;
        p.hud.get(Ids.Hud.FPS).background.border = true;
        p.hud.get(Ids.Hud.FPS).anchor = Anchor.BOTTOM_RIGHT;
        p.graphics.fpsLimit = 75;
        p.graphics.vsync = false;
        p.graphics.renderDistanceMultiplier = 0.75f;

        String json = SyncFile.toJson(p);
        SyncPayload back = SyncFile.fromJson(json);
        assertEquals(p, back);
        assertEquals(1, back.schemaVersion);
        assertEquals(75, back.graphics.fpsLimit);
        assertEquals(Anchor.BOTTOM_RIGHT, back.hud.get(Ids.Hud.FPS).anchor);
        assertEquals(1.5f, back.features.get("cps").settings.getAsJsonObject().get("scale").getAsFloat());
    }

    @Test
    void mergePrefersIncomingAndKeepsBaseOnlyKeys() {
        SyncPayload base = SyncPayload.newPayload(Writer.LAUNCHER);
        base.hotkeys.put("zoom", new KeyBinding("key.keyboard.c", List.of()));
        base.hotkeys.put("base_only", new KeyBinding("key.keyboard.k", List.of()));
        base.hud.put("fps", new HudElement());

        SyncPayload incoming = SyncPayload.newPayload(Writer.MOD);
        incoming.hotkeys.put("zoom", new KeyBinding("key.keyboard.v", List.of("ctrl")));
        incoming.features.put("zoom", new FeatureState(true, new JsonObject()));
        incoming.graphics.fpsLimit = 60;
        incoming.theme.colors.accentStart = "#FF0000";

        SyncPayload merged = SyncFile.merge(base, incoming);
        assertEquals("key.keyboard.v", merged.hotkeys.get("zoom").key);
        assertTrue(merged.hotkeys.get("zoom").modifiers.contains("ctrl"));
        assertTrue(merged.hotkeys.containsKey("base_only"));
        assertTrue(merged.hud.containsKey("fps"));
        assertTrue(merged.features.get("zoom").enabled);
        assertEquals(Writer.MOD, merged.writtenBy);
        assertEquals(incoming.updatedAt, merged.updatedAt);
        assertEquals(60, merged.graphics.fpsLimit);
        assertEquals("#FF0000", merged.theme.colors.accentStart);

        // Base is not mutated by merge.
        assertEquals("key.keyboard.c", base.hotkeys.get("zoom").key);
    }

    @Test
    void saveAndLoadAreInverseAndUseAtomicTempCleanup(@TempDir Path dir) throws IOException {
        Path path = dir.resolve(SyncPayload.SYNC_FILE_NAME);
        SyncPayload p = SyncPayload.newPayload(Writer.MOD);
        p.hud.put("ping", new HudElement());
        SyncFile.save(path, p);
        Optional<SyncPayload> loaded = SyncFile.load(path);
        assertTrue(loaded.isPresent());
        assertEquals(p, loaded.get());

        List<Path> leftovers = new ArrayList<>();
        try (var stream = Files.list(dir)) {
            stream.filter(f -> f.getFileName().toString().contains(".tmp-"))
                    .forEach(leftovers::add);
        }
        assertTrue(leftovers.isEmpty(), "temp files should be moved away");
    }

    @Test
    void loadMissingReturnsEmpty(@TempDir Path dir) throws IOException {
        assertEquals(Optional.empty(), SyncFile.load(dir.resolve("nope.json")));
    }

    @Test
    void rejectsFutureSchema(@TempDir Path dir) throws IOException {
        SyncPayload p = SyncPayload.newPayload(Writer.LAUNCHER);
        p.schemaVersion = SyncPayload.SCHEMA_VERSION + 99;
        Path path = dir.resolve(SyncPayload.SYNC_FILE_NAME);
        SyncFile.save(path, p);
        assertThrows(SyncFile.UnsupportedSchemaException.class, () -> SyncFile.load(path));
    }

    @Test
    void migratesOlderSchemaAndFillsDefaults(@TempDir Path dir) throws IOException {
        Path path = dir.resolve(SyncPayload.SYNC_FILE_NAME);
        Files.writeString(path, "{\"schema_version\": 0, \"written_by\": \"launcher\"}");
        SyncPayload loaded = SyncFile.load(path).orElseThrow();
        assertEquals(1, loaded.schemaVersion);
        assertEquals(Writer.LAUNCHER, loaded.writtenBy);
        assertNotNull(loaded.hotkeys);
        assertNotNull(loaded.graphics);
        assertEquals("#000000", loaded.theme.colors.background);
        assertEquals("#F01425", loaded.theme.colors.accentStart);
        assertEquals("classic", loaded.theme.id);
    }

    @Test
    void rejectsMalformedJson(@TempDir Path dir) throws IOException {
        Path path = dir.resolve(SyncPayload.SYNC_FILE_NAME);
        Files.writeString(path, "{not valid json");
        assertThrows(SyncFile.InvalidSyncFileException.class, () -> SyncFile.load(path));
    }

    @Test
    void mergeByTimestampUsesNewerAsIncoming() {
        SyncPayload older = SyncPayload.newPayload(Writer.LAUNCHER);
        older.updatedAt = "2025-01-01T00:00:00Z";
        older.hotkeys.put("zoom", new KeyBinding("key.keyboard.c", List.of()));
        older.hud.put("fps", new HudElement());

        SyncPayload newer = SyncPayload.newPayload(Writer.MOD);
        newer.updatedAt = "2025-01-02T00:00:00Z";
        newer.hotkeys.put("zoom", new KeyBinding("key.keyboard.v", List.of()));

        SyncPayload merged = SyncFile.mergeByTimestamp(older, newer);
        assertEquals(Writer.MOD, merged.writtenBy);
        assertEquals("key.keyboard.v", merged.hotkeys.get("zoom").key);
        assertTrue(merged.hud.containsKey("fps"));

        // Argument order does not change the winner.
        SyncPayload reversed = SyncFile.mergeByTimestamp(newer, older);
        assertEquals(Writer.MOD, reversed.writtenBy);
        assertEquals("key.keyboard.v", reversed.hotkeys.get("zoom").key);
    }

    @Test
    void keyConflictsDetectSameChordAndIgnoreUnknown() {
        Map<String, KeyBinding> bindings = new TreeMap<>();
        bindings.put("zoom", new KeyBinding("key.keyboard.c", List.of()));
        bindings.put("open_mod_menu", new KeyBinding("key.keyboard.c", List.of()));
        bindings.put("toggle_hud", new KeyBinding("key.keyboard.unknown", List.of()));
        bindings.put("fullbright", new KeyBinding("key.keyboard.c", List.of("ctrl")));

        List<KeyConflict> conflicts = KeyConflictDetector.findConflicts(bindings);
        assertEquals(1, conflicts.size());
        assertEquals("key.keyboard.c", conflicts.get(0).key());
        assertEquals(List.of("open_mod_menu", "zoom"), conflicts.get(0).actions());
        assertTrue(conflicts.get(0).modifiers().isEmpty());

        Map<String, dev.vesper.keybind.KeyBinding> domain = new TreeMap<>();
        domain.put("zoom", dev.vesper.keybind.KeyBinding.fromSync(new KeyBinding("key.keyboard.x", List.of())));
        domain.put("toggle_hud", dev.vesper.keybind.KeyBinding.fromSync(new KeyBinding("key.keyboard.x", List.of())));
        assertEquals(1, KeyConflictDetector.findDomainConflicts(domain).size());
    }

    @Test
    void normalizationRepairsNullFields() {
        SyncPayload p = SyncPayload.newPayload(Writer.MOD);
        p.hotkeys = null;
        p.hud = null;
        p.features = null;
        p.graphics = null;
        p.theme = null;
        p.writtenBy = null;
        p.updatedAt = null;
        p.normalize();
        assertNotNull(p.hotkeys);
        assertNotNull(p.hud);
        assertNotNull(p.features);
        assertNotNull(p.graphics);
        assertNotNull(p.theme);
        assertEquals(Presets.classic(), p.theme);
        assertEquals(Writer.LAUNCHER, p.writtenBy);
        assertNotNull(p.updatedAt);
    }
}
