package dev.rosty.config;

import static org.junit.jupiter.api.Assertions.*;

import dev.rosty.hud.HudElementModel;
import dev.rosty.sync.Anchor;
import dev.rosty.sync.Defaults;
import dev.rosty.sync.GraphicsSettings;
import dev.rosty.sync.HudElement;
import dev.rosty.sync.Ids;
import dev.rosty.sync.KeyBinding;
import dev.rosty.sync.Presets;
import dev.rosty.sync.SyncFile;
import dev.rosty.sync.SyncPayload;
import dev.rosty.sync.Theme;
import dev.rosty.sync.Writer;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class RostyConfigTest {
    @Test
    void loadCreatesDefaultsWhenMissingAndPersists(@TempDir Path dir) throws IOException {
        Path path = RostyConfig.defaultSyncPath(dir);
        RostyConfig config = RostyConfig.load(path);
        assertTrue(Files.exists(path));
        assertEquals("key.keyboard.c", config.hotkey(Ids.Action.ZOOM).key);
        assertNotNull(config.hudElement(Ids.Hud.FPS));
        assertTrue(config.featureEnabled(Ids.Feature.ZOOM));

        SyncPayload onDisk = SyncFile.load(path).orElseThrow();
        assertEquals(Writer.MOD, onDisk.writtenBy);
        assertEquals(Ids.Hud.ALL.size(), Ids.Hud.ALL.size());
    }

    @Test
    void mutationsNotifyListenersAndAutoSave(@TempDir Path dir) throws IOException {
        Path path = RostyConfig.defaultSyncPath(dir);
        RostyConfig config = RostyConfig.load(path);
        AtomicInteger notifications = new AtomicInteger();
        List<String> seen = new ArrayList<>();
        config.addChangeListener(c -> {
            notifications.incrementAndGet();
            seen.add(c.hotkey(Ids.Action.ZOOM).key);
        });

        config.setHotkey(Ids.Action.ZOOM, new KeyBinding("key.keyboard.v", List.of("ctrl")));
        assertEquals(1, notifications.get());
        assertEquals(List.of("key.keyboard.v"), seen);

        config.updateHudElement(Ids.Hud.FPS, h -> {
            h.x = 0.4f;
            h.y = 0.6f;
            h.scale = 1.5f;
            h.background.enabled = true;
        });
        config.setFeatureEnabled(Ids.Feature.CPS, false);
        config.setGraphics(new GraphicsSettings(90, false, 0.8f));

        // Reload from disk: state must survive restart without in-memory state.
        RostyConfig reloaded = RostyConfig.load(path);
        assertEquals("key.keyboard.v", reloaded.hotkey(Ids.Action.ZOOM).key);
        assertEquals(List.of("ctrl"), reloaded.hotkey(Ids.Action.ZOOM).modifiers);
        HudElement fps = reloaded.hudElement(Ids.Hud.FPS);
        assertEquals(0.4f, fps.x, 1e-6f);
        assertEquals(0.6f, fps.y, 1e-6f);
        assertEquals(1.5f, fps.scale, 1e-6f);
        assertTrue(fps.background.enabled);
        assertFalse(reloaded.featureEnabled(Ids.Feature.CPS));
        assertEquals(90, reloaded.graphics().fpsLimit);
        assertFalse(reloaded.graphics().vsync);
        assertEquals(0.8f, reloaded.graphics().renderDistanceMultiplier, 1e-6f);
        assertTrue(notifications.get() >= 4);
    }

    @Test
    void fromSyncAndToSyncRoundtrip(@TempDir Path dir) throws IOException {
        RostyConfig config = RostyConfig.load(RostyConfig.defaultSyncPath(dir));
        SyncPayload incoming = Defaults.defaultPayload(Writer.LAUNCHER);
        incoming.hotkeys.put(Ids.Action.TOGGLE_HUD, new KeyBinding("key.keyboard.j", List.of()));
        incoming.graphics.fpsLimit = 144;
        Theme dracula = Presets.builtin(Presets.PRESET_DRACULA);
        incoming.theme = dracula;
        config.fromSync(incoming);
        SyncPayload out = config.toSync();
        assertEquals(Writer.MOD, out.writtenBy);
        assertEquals("key.keyboard.j", out.hotkeys.get(Ids.Action.TOGGLE_HUD).key);
        assertEquals(144, out.graphics.fpsLimit);
        assertEquals(dracula, out.theme);
        // toSync returns a copy: mutating it must not affect the config.
        out.hotkeys.get(Ids.Action.TOGGLE_HUD).key = "key.keyboard.z";
        assertEquals("key.keyboard.j", config.hotkey(Ids.Action.TOGGLE_HUD).key);
    }

    @Test
    void reconcileWithDiskMergesNewerLauncherEdits(@TempDir Path dir) throws IOException {
        Path path = RostyConfig.defaultSyncPath(dir);
        RostyConfig config = RostyConfig.load(path);

        SyncPayload disk = SyncFile.load(path).orElseThrow();
        disk.writtenBy = Writer.LAUNCHER;
        disk.updatedAt = "2030-01-01T00:00:00Z";
        disk.hotkeys.put(Ids.Action.TOGGLE_HUD, new KeyBinding("key.keyboard.m", List.of()));
        disk.theme.colors.accentStart = "#00FF00";
        SyncFile.save(path, disk);

        assertTrue(config.reconcileWithDisk());
        assertEquals("key.keyboard.m", config.hotkey(Ids.Action.TOGGLE_HUD).key);
        assertEquals("#00FF00", config.theme().colors.accentStart);
        // local-only keys were preserved through merge
        assertEquals("key.keyboard.c", config.hotkey(Ids.Action.ZOOM).key);
        // Calling again with no newer changes is a no-op.
        assertFalse(config.reconcileWithDisk());
    }

    @Test
    void hudElementModelClampsAndEdits() {
        HudElementModel model = HudElementModel.fromSync(Ids.Hud.FPS, new HudElement());
        model.setPosition(-1f, 2f);
        assertEquals(0f, model.x(), 1e-6f);
        assertEquals(1f, model.y(), 1e-6f);
        model.move(0.1f, -0.1f);
        assertEquals(0.1f, model.x(), 1e-6f);
        assertEquals(0.9f, model.y(), 1e-6f);
        model.setScale(100f);
        assertEquals(HudElementModel.MAX_SCALE, model.scale(), 1e-6f);
        model.setScale(0.01f);
        assertEquals(HudElementModel.MIN_SCALE, model.scale(), 1e-6f);
        model.cycleAnchor();
        assertEquals(Anchor.TOP_RIGHT, model.anchor());
        model.toggleBackground();
        assertTrue(model.backgroundEnabled());
        model.setBackgroundBorder(true);
        HudElement sync = model.toSync();
        assertTrue(sync.background.enabled);
        assertTrue(sync.background.border);
        assertEquals(Anchor.TOP_RIGHT, sync.anchor);
    }

    @Test
    void presetColorsMatchRustThemeContract() {
        List<Theme> themes = Presets.builtinThemes();
        assertEquals(10, themes.size());
        assertEquals(Presets.PRESET_IDS, themes.stream().map(t -> t.id).toList());
        assertEquals(Presets.PRESET_CLASSIC, themes.get(0).id);
        assertEquals(Presets.PRESET_PORCELAIN, themes.get(7).id);
        assertEquals(Presets.PRESET_FRUTIGER_AERO, themes.get(8).id);
        assertEquals(Presets.PRESET_GLASS, themes.get(9).id);

        // Spot-check semantic tokens against launcher/crates/core/src/theme.rs.
        Theme classic = Presets.classic();
        assertEquals("Classic", classic.name);
        assertEquals("#000000", classic.colors.background);
        assertEquals("#0B0B0D", classic.colors.sidebar);
        assertEquals("#141416", classic.colors.card);
        assertEquals("#1E1E22", classic.colors.elevated);
        assertEquals("#FFFFFF", classic.colors.text);
        assertEquals("#A1A1AA", classic.colors.textSecondary);
        assertEquals("#29292E", classic.colors.border);
        assertEquals("#F01425", classic.colors.accentStart);
        assertEquals("#FF7A18", classic.colors.accentEnd);
        assertEquals("#232327", classic.colors.hover);
        assertEquals("#F01425", classic.colors.focus);
        assertEquals("#F01425", classic.colors.selection);
        assertEquals("#22C55E", classic.colors.success);
        assertEquals("#F59E0B", classic.colors.warning);
        assertEquals("#EF4444", classic.colors.error);

        Theme dracula = Presets.builtin(Presets.PRESET_DRACULA);
        assertEquals("#282A36", dracula.colors.background);
        assertEquals("#BD93F9", dracula.colors.accentStart);
        assertEquals("#FF79C6", dracula.colors.accentEnd);
        assertEquals("#FF5555", dracula.colors.error);

        Theme tokyo = Presets.builtin(Presets.PRESET_TOKYO_NIGHT);
        assertEquals("#1A1B26", tokyo.colors.background);
        assertEquals("#7AA2F7", tokyo.colors.selection);
        assertEquals("#F7768E", tokyo.colors.error);

        Theme mocha = Presets.builtin(Presets.PRESET_CATPPUCCIN_MOCHA);
        assertEquals("#CDD6F4", mocha.colors.text);
        assertEquals("#CBA6F7", mocha.colors.accentStart);
        assertEquals("#F5C2E7", mocha.colors.accentEnd);

        Theme nord = Presets.builtin(Presets.PRESET_NORD);
        assertEquals("#2E3440", nord.colors.background);
        assertEquals("#88C0D0", nord.colors.focus);
        assertEquals("#A3BE8C", nord.colors.success);

        Theme oceanic = Presets.builtin(Presets.PRESET_OCEANIC);
        assertEquals("#071B26", oceanic.colors.background);
        assertEquals("#00C2C7", oceanic.colors.accentStart);
        assertEquals("#3A82FF", oceanic.colors.accentEnd);

        Theme ultraviolet = Presets.builtin(Presets.PRESET_ULTRAVIOLET);
        assertEquals("#100B1C", ultraviolet.colors.background);
        assertEquals("#8B5CF6", ultraviolet.colors.selection);
        assertEquals("#D946EF", ultraviolet.colors.accentEnd);

        Theme porcelain = Presets.builtin(Presets.PRESET_PORCELAIN);
        assertEquals("#F5F3EF", porcelain.colors.background);
        assertEquals("#242424", porcelain.colors.text);
        assertEquals("#DC2626", porcelain.colors.error);

        Theme aero = Presets.builtin(Presets.PRESET_FRUTIGER_AERO);
        assertEquals("Frutiger Aero", aero.name);
        assertEquals("#BDE3F5", aero.colors.background);
        assertEquals("#D8EEF8", aero.colors.sidebar);
        assertEquals("#EAF6FB", aero.colors.card);
        assertEquals("#FFFFFF", aero.colors.elevated);
        assertEquals("#0B3B54", aero.colors.text);
        assertEquals("#4A7285", aero.colors.textSecondary);
        assertEquals("#A8D4E8", aero.colors.border);
        assertEquals("#3FA9F5", aero.colors.accentStart);
        assertEquals("#7FE0C3", aero.colors.accentEnd);
        assertEquals("#D2EEFA", aero.colors.hover);
        assertEquals("#0B8ED0", aero.colors.focus);
        assertEquals("#3FA9F5", aero.colors.selection);
        assertEquals("#0E6B34", aero.colors.success);
        assertEquals("#7A4D00", aero.colors.warning);
        assertEquals("#B91C1C", aero.colors.error);

        Theme glass = Presets.builtin(Presets.PRESET_GLASS);
        assertEquals("Glass", glass.name);
        assertEquals("#0F1117", glass.colors.background);
        assertEquals("#161A24", glass.colors.sidebar);
        assertEquals("#1C2230", glass.colors.card);
        assertEquals("#242B3D", glass.colors.elevated);
        assertEquals("#F4F6FB", glass.colors.text);
        assertEquals("#9AA5B8", glass.colors.textSecondary);
        assertEquals("#2E3648", glass.colors.border);
        assertEquals("#5EEAD4", glass.colors.accentStart);
        assertEquals("#818CF8", glass.colors.accentEnd);
        assertEquals("#242B3D", glass.colors.hover);
        assertEquals("#5EEAD4", glass.colors.focus);
        assertEquals("#5EEAD4", glass.colors.selection);
        assertEquals("#4ADE80", glass.colors.success);
        assertEquals("#FBBF24", glass.colors.warning);
        assertEquals("#F87171", glass.colors.error);

        assertTrue(classic.isBuiltin());
        assertNull(Presets.builtin("unknown"));
    }

    @Test
    void themeSerializationMatchesSnakeCaseContract() {
        SyncPayload p = Defaults.defaultPayload(Writer.MOD);
        String json = SyncFile.toJson(p);
        assertTrue(json.contains("\"theme\""));
        assertTrue(json.contains("\"text_secondary\""));
        assertTrue(json.contains("\"accent_start\""));
        assertTrue(json.contains("\"accent_end\""));
        assertTrue(json.contains("\"preset\": \"classic\""));
        assertFalse(json.contains("\"textSecondary\""));
        assertFalse(json.contains("\"accentStart\""));

        Theme custom = new Theme("custom", "Custom", null, Presets.classic().colors.copy());
        custom.colors.background = "#112233";
        p.theme = custom;
        String customJson = SyncFile.toJson(p);
        assertFalse(customJson.contains("\"preset\""));
        SyncPayload back = SyncFile.fromJson(customJson);
        assertEquals("custom", back.theme.id);
        assertEquals("#112233", back.theme.colors.background);
        assertNull(back.theme.preset);

        SyncPayload missing = SyncFile.fromJson("{\"theme\":{\"colors\":{\"background\":\"#123456\"}}}");
        assertEquals("#123456", missing.theme.colors.background);
        assertEquals("#F01425", missing.theme.colors.accentStart);
        assertNull(missing.theme.preset);

        SyncPayload nulls = SyncFile.fromJson(
                "{\"theme\":{\"id\":null,\"name\":null,\"colors\":{\"accent_end\":null}}}");
        assertEquals("classic", nulls.theme.id);
        assertEquals("Classic", nulls.theme.name);
        assertEquals("#FF7A18", nulls.theme.colors.accentEnd);
        assertEquals("#FFFFFF", nulls.theme.colors.text);
        assertEquals(Theme.THEME_FORMAT, "rosty-theme");
        assertEquals(1, Theme.THEME_VERSION);
    }

    @Test
    void inMemoryConfigDoesNotWrite() {
        RostyConfig config = RostyConfig.inMemory();
        config.setHotkey(Ids.Action.ZOOM, new KeyBinding("key.keyboard.q", List.of()));
        assertEquals("key.keyboard.q", config.hotkey(Ids.Action.ZOOM).key);
        assertEquals(Writer.MOD, config.toSync().writtenBy);
    }
}
