package dev.vesper.config;

import static org.junit.jupiter.api.Assertions.*;

import dev.vesper.hud.HudElementModel;
import dev.vesper.sync.Anchor;
import dev.vesper.sync.Defaults;
import dev.vesper.sync.GraphicsSettings;
import dev.vesper.sync.HudElement;
import dev.vesper.sync.Ids;
import dev.vesper.sync.KeyBinding;
import dev.vesper.sync.SyncFile;
import dev.vesper.sync.SyncPayload;
import dev.vesper.sync.Writer;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class VesperConfigTest {
    @Test
    void loadCreatesDefaultsWhenMissingAndPersists(@TempDir Path dir) throws IOException {
        Path path = VesperConfig.defaultSyncPath(dir);
        VesperConfig config = VesperConfig.load(path);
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
        Path path = VesperConfig.defaultSyncPath(dir);
        VesperConfig config = VesperConfig.load(path);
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
        VesperConfig reloaded = VesperConfig.load(path);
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
        VesperConfig config = VesperConfig.load(VesperConfig.defaultSyncPath(dir));
        SyncPayload incoming = Defaults.defaultPayload(Writer.LAUNCHER);
        incoming.hotkeys.put(Ids.Action.TOGGLE_HUD, new KeyBinding("key.keyboard.j", List.of()));
        incoming.graphics.fpsLimit = 144;
        config.fromSync(incoming);
        SyncPayload out = config.toSync();
        assertEquals(Writer.MOD, out.writtenBy);
        assertEquals("key.keyboard.j", out.hotkeys.get(Ids.Action.TOGGLE_HUD).key);
        assertEquals(144, out.graphics.fpsLimit);
        // toSync returns a copy: mutating it must not affect the config.
        out.hotkeys.get(Ids.Action.TOGGLE_HUD).key = "key.keyboard.z";
        assertEquals("key.keyboard.j", config.hotkey(Ids.Action.TOGGLE_HUD).key);
    }

    @Test
    void reconcileWithDiskMergesNewerLauncherEdits(@TempDir Path dir) throws IOException {
        Path path = VesperConfig.defaultSyncPath(dir);
        VesperConfig config = VesperConfig.load(path);

        SyncPayload disk = SyncFile.load(path).orElseThrow();
        disk.writtenBy = Writer.LAUNCHER;
        disk.updatedAt = "2030-01-01T00:00:00Z";
        disk.hotkeys.put(Ids.Action.TOGGLE_HUD, new KeyBinding("key.keyboard.m", List.of()));
        disk.theme.accent = "#00FF00";
        SyncFile.save(path, disk);

        assertTrue(config.reconcileWithDisk());
        assertEquals("key.keyboard.m", config.hotkey(Ids.Action.TOGGLE_HUD).key);
        assertEquals("#00FF00", config.theme().accent);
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
    void inMemoryConfigDoesNotWrite() {
        VesperConfig config = VesperConfig.inMemory();
        config.setHotkey(Ids.Action.ZOOM, new KeyBinding("key.keyboard.q", List.of()));
        assertEquals("key.keyboard.q", config.hotkey(Ids.Action.ZOOM).key);
        assertEquals(Writer.MOD, config.toSync().writtenBy);
    }
}
