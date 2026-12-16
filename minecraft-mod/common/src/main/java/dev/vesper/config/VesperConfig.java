package dev.vesper.config;

import dev.vesper.sync.Defaults;
import dev.vesper.sync.FeatureState;
import dev.vesper.sync.GraphicsSettings;
import dev.vesper.sync.HudElement;
import dev.vesper.sync.KeyBinding;
import dev.vesper.sync.Presets;
import dev.vesper.sync.SyncFile;
import dev.vesper.sync.SyncPayload;
import dev.vesper.sync.Theme;
import dev.vesper.sync.Writer;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import java.util.function.Consumer;
import java.util.logging.Level;
import java.util.logging.Logger;

/**
 * In-memory Vesper configuration backed by {@code vesper-sync.json}.
 *
 * <p>Loader adapters own one instance; every mutation updates the payload
 * timestamp/writer, notifies listeners, and (when auto-save is enabled) writes
 * the file atomically so settings persist across restarts and while the
 * launcher is closed.</p>
 */
public final class VesperConfig {
    private static final Logger LOG = Logger.getLogger(VesperConfig.class.getName());

    private final Path path;
    private final boolean autoSave;
    private final List<Consumer<VesperConfig>> listeners = new ArrayList<>();
    private SyncPayload payload;

    public VesperConfig(Path path, SyncPayload payload, boolean autoSave) {
        this.path = path;
        this.autoSave = autoSave;
        this.payload = payload == null
                ? Defaults.defaultPayload(Writer.MOD)
                : Defaults.withDefaults(payload);
        this.payload.writtenBy = Writer.MOD;
    }

    /**
     * Load configuration from {@code path}. Missing files start from defaults
     * ({@link Defaults#defaultPayload(Writer)} with writer {@code mod}) and are
     * written immediately when auto-save is enabled.
     */
    public static VesperConfig load(Path path) throws IOException {
        return load(path, true);
    }

    public static VesperConfig load(Path path, boolean autoSave) throws IOException {
        Optional<SyncPayload> loaded = SyncFile.load(path);
        SyncPayload payload;
        boolean created = false;
        if (loaded.isPresent()) {
            payload = Defaults.withDefaults(loaded.get());
        } else {
            payload = Defaults.defaultPayload(Writer.MOD);
            created = true;
        }
        VesperConfig config = new VesperConfig(path, payload, autoSave);
        if (created && autoSave) {
            config.saveNow();
        }
        return config;
    }

    /** In-memory config with defaults and no backing file writes. */
    public static VesperConfig inMemory() {
        return new VesperConfig(null, Defaults.defaultPayload(Writer.MOD), false);
    }

    /** Default sync-file location inside a game/instance directory. */
    public static Path defaultSyncPath(Path gameDir) {
        return gameDir.resolve(SyncPayload.SYNC_FILE_NAME);
    }

    public Path path() {
        return path;
    }

    public synchronized SyncPayload toSync() {
        SyncPayload out = payload.copy();
        out.writtenBy = Writer.MOD;
        out.normalize();
        return out;
    }

    /** Replace the in-memory state from a sync payload (e.g. launcher update). */
    public synchronized void fromSync(SyncPayload incoming) {
        if (incoming == null) {
            return;
        }
        SyncPayload next = Defaults.withDefaults(incoming);
        next.writtenBy = Writer.MOD;
        next.updatedAt = SyncPayload.nowRfc3339();
        this.payload = next;
        persistAndNotify();
    }

    public synchronized Map<String, KeyBinding> hotkeys() {
        Map<String, KeyBinding> out = new TreeMap<>();
        for (Map.Entry<String, KeyBinding> e : payload.hotkeys.entrySet()) {
            out.put(e.getKey(), e.getValue().copy());
        }
        return out;
    }

    public synchronized KeyBinding hotkey(String actionId) {
        KeyBinding b = payload.hotkeys.get(actionId);
        return b == null ? null : b.copy();
    }

    public synchronized void setHotkey(String actionId, KeyBinding binding) {
        mutate(p -> {
            if (binding == null) {
                p.hotkeys.remove(actionId);
            } else {
                p.hotkeys.put(actionId, binding.copy());
            }
        });
    }

    public synchronized Map<String, HudElement> hud() {
        Map<String, HudElement> out = new TreeMap<>();
        for (Map.Entry<String, HudElement> e : payload.hud.entrySet()) {
            out.put(e.getKey(), e.getValue().copy());
        }
        return out;
    }

    public synchronized HudElement hudElement(String elementId) {
        HudElement h = payload.hud.get(elementId);
        return h == null ? null : h.copy();
    }

    public synchronized void setHudElement(String elementId, HudElement element) {
        mutate(p -> {
            if (element == null) {
                p.hud.remove(elementId);
            } else {
                p.hud.put(elementId, element.copy());
            }
        });
    }

    /** Update an existing HUD element in place; no-op if the id is absent. */
    public synchronized boolean updateHudElement(String elementId, Consumer<HudElement> updater) {
        if (!payload.hud.containsKey(elementId) || updater == null) {
            return false;
        }
        mutate(p -> {
            HudElement h = p.hud.get(elementId);
            if (h != null) {
                updater.accept(h);
                h.normalize();
            }
        });
        return true;
    }

    public synchronized Map<String, FeatureState> features() {
        Map<String, FeatureState> out = new TreeMap<>();
        for (Map.Entry<String, FeatureState> e : payload.features.entrySet()) {
            out.put(e.getKey(), e.getValue().copy());
        }
        return out;
    }

    public synchronized boolean featureEnabled(String featureId) {
        FeatureState f = payload.features.get(featureId);
        return f != null && f.enabled;
    }

    public synchronized void setFeatureEnabled(String featureId, boolean enabled) {
        mutate(p -> {
            FeatureState f = p.features.get(featureId);
            if (f == null) {
                f = new FeatureState(enabled, new com.google.gson.JsonObject());
                p.features.put(featureId, f);
            } else {
                f.enabled = enabled;
            }
        });
    }

    public synchronized void toggleFeature(String featureId) {
        mutate(p -> {
            FeatureState f = p.features.get(featureId);
            if (f == null) {
                p.features.put(featureId, new FeatureState(true, new com.google.gson.JsonObject()));
            } else {
                f.enabled = !f.enabled;
            }
        });
    }

    public synchronized GraphicsSettings graphics() {
        return payload.graphics.copy();
    }

    public synchronized void setGraphics(GraphicsSettings graphics) {
        mutate(p -> p.graphics = graphics == null ? new GraphicsSettings() : graphics.copy());
    }

    public synchronized Theme theme() {
        return payload.theme.copy();
    }

    public synchronized void setTheme(Theme theme) {
        mutate(p -> p.theme = theme == null ? Presets.classic() : theme.copy());
    }

    /** Apply an arbitrary mutation, then timestamp, auto-save and notify. */
    public synchronized void mutate(Consumer<SyncPayload> mutation) {
        if (mutation == null) {
            return;
        }
        mutation.accept(payload);
        payload.writtenBy = Writer.MOD;
        payload.updatedAt = SyncPayload.nowRfc3339();
        payload.normalize();
        persistAndNotify();
    }

    private void persistAndNotify() {
        if (autoSave) {
            try {
                saveNow();
            } catch (IOException e) {
                LOG.log(Level.WARNING, "Failed to auto-save Vesper config to " + path, e);
            }
        }
        notifyListeners();
    }

    public synchronized void saveNow() throws IOException {
        if (path == null) {
            return;
        }
        SyncFile.save(path, payload);
    }

    /**
     * Reconcile with the sync file on disk. Returns true if the in-memory
     * state changed (newer disk content was merged in). Saves when needed.
     */
    public synchronized boolean reconcileWithDisk() throws IOException {
        if (path == null) {
            return false;
        }
        Optional<SyncPayload> disk = SyncFile.load(path);
        if (disk.isEmpty()) {
            return false;
        }
        SyncPayload diskPayload = Defaults.withDefaults(disk.get());
        java.time.OffsetDateTime localTs = payload.updatedAtInstant();
        java.time.OffsetDateTime diskTs = diskPayload.updatedAtInstant();
        boolean diskNewer = diskTs != null && (localTs == null || diskTs.isAfter(localTs));
        if (!diskNewer) {
            return false;
        }
        payload = Defaults.withDefaults(SyncFile.merge(payload, diskPayload));
        payload.writtenBy = Writer.MOD;
        payload.updatedAt = SyncPayload.nowRfc3339();
        payload.normalize();
        persistAndNotify();
        return true;
    }

    public synchronized void addChangeListener(Consumer<VesperConfig> listener) {
        if (listener != null) {
            listeners.add(listener);
        }
    }

    public synchronized void removeChangeListener(Consumer<VesperConfig> listener) {
        listeners.remove(listener);
    }

    private void notifyListeners() {
        List<Consumer<VesperConfig>> copy;
        synchronized (this) {
            copy = new ArrayList<>(listeners);
        }
        for (Consumer<VesperConfig> listener : copy) {
            try {
                listener.accept(this);
            } catch (RuntimeException e) {
                LOG.log(Level.WARNING, "Vesper config change listener failed", e);
            }
        }
    }

    /**
     * Wrap an operation's IO failure as unchecked, for callers that cannot
     * throw (e.g. UI event handlers).
     */
    public static UncheckedIOException unchecked(IOException e) {
        return new UncheckedIOException(e);
    }
}
