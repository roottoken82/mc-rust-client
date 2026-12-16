package dev.vesper.mojmap;

import com.mojang.blaze3d.platform.InputConstants;
import dev.vesper.config.VesperConfig;
import dev.vesper.sync.Defaults;
import dev.vesper.sync.GraphicsSettings;
import dev.vesper.sync.Ids;
import dev.vesper.sync.SyncFile;
import dev.vesper.sync.Theme;
import java.io.IOException;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import java.util.logging.Level;
import java.util.logging.Logger;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.network.chat.Component;

/**
 * Shared Mojang-mapped client runtime for the Forge and NeoForge adapters:
 * config load/auto-save, key mappings, tick handling, graphics/fullbright/zoom
 * application, HUD rendering and screen navigation. Loader entrypoints only
 * wire events to this class.
 */
public final class MojmapClient {
    private static final Logger LOG = Logger.getLogger("vesper");
    public static final String CATEGORY = "category.vesper";

    public static final List<String> ACTIONS = List.of(
            Ids.Action.ZOOM,
            Ids.Action.OPEN_MOD_MENU,
            Ids.Action.TOGGLE_HUD,
            Ids.Action.OPEN_HUD_EDITOR,
            Ids.Action.TOGGLE_SPRINT,
            Ids.Action.FULLBRIGHT
    );

    private final VesperConfig config;
    private final MojmapHudRenderer hudRenderer;
    private final Map<String, KeyMapping> keyMappings = new LinkedHashMap<>();
    private boolean hudVisible = true;
    private long sessionTicks;
    private long tickCounter;
    private GraphicsSettings appliedGraphics;
    private int baseViewDistance = -1;
    private boolean zoomHeld;
    private int preZoomFov;
    private boolean fullbrightApplied;
    private double savedGamma = 0.5;

    public MojmapClient(Path gameDir) {
        this.config = loadConfig(gameDir);
        this.hudRenderer = new MojmapHudRenderer(this);
        createKeyMappings();
        this.config.addChangeListener(c -> {
            applyGraphicsIfChanged();
            applyFullbright(Minecraft.getInstance(), c.featureEnabled(Ids.Feature.FULLBRIGHT));
        });
        applyGraphicsIfChanged();
        applyFullbright(Minecraft.getInstance(), config.featureEnabled(Ids.Feature.FULLBRIGHT));
    }

    private static VesperConfig loadConfig(Path gameDir) {
        Path path = VesperConfig.defaultSyncPath(gameDir);
        try {
            return VesperConfig.load(path);
        } catch (IOException | SyncFile.UnsupportedSchemaException | SyncFile.InvalidSyncFileException e) {
            LOG.log(Level.SEVERE, "Unable to load " + path + "; running with in-memory defaults", e);
            return VesperConfig.inMemory();
        }
    }

    private void createKeyMappings() {
        Map<String, dev.vesper.sync.KeyBinding> defaults = Defaults.defaultHotkeys();
        for (String action : ACTIONS) {
            dev.vesper.sync.KeyBinding binding = config.hotkey(action);
            String keyId = binding != null ? binding.key : null;
            if (keyId == null || keyId.isBlank()) {
                dev.vesper.sync.KeyBinding def = defaults.get(action);
                keyId = def == null ? dev.vesper.sync.KeyBinding.UNKNOWN_KEY : def.key;
            }
            KeyMapping mapping = new KeyMapping("key.vesper." + action, -1, CATEGORY);
            mapping.setKey(resolveKey(keyId));
            keyMappings.put(action, mapping);
        }
    }

    /** Feed every KeyMapping to the loader's RegisterKeyMappingsEvent. */
    public void registerKeys(Consumer<KeyMapping> registrar) {
        for (KeyMapping mapping : keyMappings.values()) {
            registrar.accept(mapping);
        }
    }

    private static InputConstants.Key resolveKey(String keyId) {
        if (keyId == null || keyId.isBlank() || dev.vesper.sync.KeyBinding.UNKNOWN_KEY.equals(keyId)) {
            return InputConstants.UNKNOWN;
        }
        try {
            return InputConstants.getKey(keyId);
        } catch (RuntimeException e) {
            return InputConstants.UNKNOWN;
        }
    }

    public VesperConfig config() {
        return config;
    }

    public MojmapHudRenderer hudRenderer() {
        return hudRenderer;
    }

    public boolean hudVisible() {
        return hudVisible;
    }

    public long sessionSeconds() {
        return sessionTicks / 20L;
    }

    public void setActionKey(String actionId, dev.vesper.sync.KeyBinding binding) {
        KeyMapping mapping = keyMappings.get(actionId);
        if (mapping == null || binding == null) {
            return;
        }
        mapping.setKey(resolveKey(binding.key));
        KeyMapping.resetMapping();
    }

    public void applyGraphicsIfChanged() {
        Minecraft mc = Minecraft.getInstance();
        if (mc == null || mc.options == null) {
            return;
        }
        GraphicsSettings graphics = config.graphics();
        if (graphics.equals(appliedGraphics)) {
            return;
        }
        if (baseViewDistance <= 0) {
            baseViewDistance = mc.options.renderDistance().get();
        }
        int fps = graphics.fpsLimit <= 0 ? 260 : Math.max(10, Math.min(260, graphics.fpsLimit));
        mc.options.framerateLimit().set(fps);
        mc.options.enableVsync().set(graphics.vsync);
        int target = (int) Math.round(baseViewDistance * graphics.renderDistanceMultiplier);
        target = Math.max(2, Math.min(32, target));
        mc.options.renderDistance().set(target);
        appliedGraphics = graphics.copy();
    }

    private void applyFullbright(Minecraft mc, boolean enabled) {
        if (mc == null || mc.options == null) {
            return;
        }
        if (enabled == fullbrightApplied) {
            return;
        }
        if (enabled) {
            savedGamma = mc.options.gamma().get();
            mc.options.gamma().set(1.0);
        } else {
            mc.options.gamma().set(savedGamma);
        }
        fullbrightApplied = enabled;
    }

    public void onMouseButton(int button, int action) {
        MojmapClickStats.onMouseButton(button, action);
    }

    public void renderHud(GuiGraphics graphics) {
        hudRenderer.render(graphics);
    }

    public void onClientTick() {
        Minecraft mc = Minecraft.getInstance();
        if (mc == null) {
            return;
        }
        tickCounter++;
        if (mc.player != null && mc.level != null) {
            sessionTicks++;
        }
        if (tickCounter % 100L == 0L) {
            try {
                if (config.reconcileWithDisk()) {
                    applyGraphicsIfChanged();
                }
            } catch (IOException e) {
                LOG.log(Level.WARNING, "Failed to reconcile Vesper sync file", e);
            }
        }
        handleActionKeys(mc);
        updateZoom(mc);
        applyToggleSprint(mc);
        applyGraphicsIfChanged();
        applyFullbright(mc, config.featureEnabled(Ids.Feature.FULLBRIGHT));
    }

    private void handleActionKeys(Minecraft mc) {
        if (mc.screen != null) {
            for (KeyMapping mapping : keyMappings.values()) {
                while (mapping.consumeClick()) {
                    // Consume presses while a screen owns input.
                }
            }
            return;
        }
        KeyMapping openMenu = keyMappings.get(Ids.Action.OPEN_MOD_MENU);
        if (openMenu != null && openMenu.consumeClick()) {
            mc.setScreen(new MojmapModMenuScreen(this));
            return;
        }
        KeyMapping openEditor = keyMappings.get(Ids.Action.OPEN_HUD_EDITOR);
        if (openEditor != null && openEditor.consumeClick()) {
            mc.setScreen(new MojmapHudEditorScreen(this));
            return;
        }
        KeyMapping toggleHud = keyMappings.get(Ids.Action.TOGGLE_HUD);
        if (toggleHud != null && toggleHud.consumeClick()) {
            hudVisible = !hudVisible;
            message(mc, "Vesper HUD: " + (hudVisible ? "ON" : "OFF"), hudVisible);
        }
        KeyMapping toggleSprint = keyMappings.get(Ids.Action.TOGGLE_SPRINT);
        if (toggleSprint != null && toggleSprint.consumeClick()) {
            config.toggleFeature(Ids.Feature.TOGGLE_SPRINT);
            boolean sprintOn = config.featureEnabled(Ids.Feature.TOGGLE_SPRINT);
            message(mc, "Vesper Toggle Sprint: " + (sprintOn ? "ON" : "OFF"), sprintOn);
        }
        KeyMapping fullbright = keyMappings.get(Ids.Action.FULLBRIGHT);
        if (fullbright != null && fullbright.consumeClick()) {
            config.toggleFeature(Ids.Feature.FULLBRIGHT);
            boolean on = config.featureEnabled(Ids.Feature.FULLBRIGHT);
            applyFullbright(mc, on);
            message(mc, "Vesper Fullbright: " + (on ? "ON" : "OFF"), on);
        }
    }

    private void message(Minecraft mc, String text, boolean active) {
        if (mc.player != null) {
            Theme theme = config.theme();
            int color = active ? MojmapTheme.success(theme) : MojmapTheme.textSecondary(theme);
            mc.player.displayClientMessage(
                    Component.literal(text).withStyle(style -> style.withColor(MojmapTheme.rgb(color))),
                    true
            );
        }
    }

    private void updateZoom(Minecraft mc) {
        KeyMapping zoomKey = keyMappings.get(Ids.Action.ZOOM);
        boolean wanted = zoomKey != null
                && zoomKey.isDown()
                && config.featureEnabled(Ids.Feature.ZOOM)
                && mc.screen == null
                && mc.player != null;
        if (wanted == zoomHeld) {
            return;
        }
        zoomHeld = wanted;
        if (wanted) {
            preZoomFov = mc.options.fov().get();
            mc.options.fov().set(Math.min(preZoomFov, 30));
        } else {
            mc.options.fov().set(preZoomFov);
        }
    }

    private void applyToggleSprint(Minecraft mc) {
        if (!config.featureEnabled(Ids.Feature.TOGGLE_SPRINT)
                || mc.player == null
                || mc.screen != null) {
            return;
        }
        if (mc.options.keyUp.isDown() && !mc.options.keyShift.isDown()) {
            mc.player.setSprinting(true);
        }
    }
}
