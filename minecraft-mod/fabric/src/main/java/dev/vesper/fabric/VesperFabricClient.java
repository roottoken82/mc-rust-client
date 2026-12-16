package dev.vesper.fabric;

import dev.vesper.config.VesperConfig;
import dev.vesper.sync.Defaults;
import dev.vesper.sync.GraphicsSettings;
import dev.vesper.sync.Ids;
import dev.vesper.sync.SyncFile;
import dev.vesper.sync.SyncPayload;
import dev.vesper.sync.Theme;
import java.io.IOException;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.logging.Level;
import java.util.logging.Logger;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.HudRenderCallback;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.client.util.InputUtil;
import net.minecraft.text.Text;
import org.lwjgl.glfw.GLFW;

/**
 * Fabric client entrypoint: loads {@code vesper-sync.json}, registers
 * keybindings (Fabric {@code KeyBindingHelper}), applies graphics settings,
 * renders the HUD and opens the mod menu / HUD editor screens.
 */
public final class VesperFabricClient implements ClientModInitializer {
    private static final Logger LOG = Logger.getLogger("vesper");
    private static final String CATEGORY = "category.vesper";

    public static final List<String> ACTIONS = List.of(
            Ids.Action.ZOOM,
            Ids.Action.OPEN_MOD_MENU,
            Ids.Action.TOGGLE_HUD,
            Ids.Action.OPEN_HUD_EDITOR,
            Ids.Action.TOGGLE_SPRINT,
            Ids.Action.FULLBRIGHT
    );

    private static VesperFabricClient instance;

    private final Map<String, KeyBinding> actionBindings = new LinkedHashMap<>();
    private VesperConfig config;
    private HudRenderer hudRenderer;
    private boolean hudVisible = true;
    private long sessionTicks;
    private long tickCounter;
    private GraphicsSettings appliedGraphics;
    private int baseViewDistance = -1;
    private boolean zoomHeld;
    private int preZoomFov;
    private boolean fullbrightApplied;
    private double savedGamma = 0.5;

    public static VesperFabricClient get() {
        return instance;
    }

    @Override
    public void onInitializeClient() {
        instance = this;
        config = loadConfig();
        hudRenderer = new HudRenderer(this);
        registerKeyBindings();

        config.addChangeListener(c -> {
            applyGraphicsIfChanged();
            applyFullbright(MinecraftClient.getInstance(), c.featureEnabled(Ids.Feature.FULLBRIGHT));
        });

        MinecraftClient client = MinecraftClient.getInstance();
        if (client != null) {
            applyGraphicsIfChanged();
            applyFullbright(client, config.featureEnabled(Ids.Feature.FULLBRIGHT));
        }

        ClientTickEvents.END_CLIENT_TICK.register(this::onEndTick);
        HudRenderCallback.EVENT.register(hudRenderer::render);
        ClientLifecycleEvents.CLIENT_STOPPING.register(c -> {
            try {
                if (config != null) {
                    config.saveNow();
                }
            } catch (IOException e) {
                LOG.log(Level.WARNING, "Failed to save Vesper config on shutdown", e);
            }
        });
    }

    private static VesperConfig loadConfig() {
        java.nio.file.Path path =
                VesperConfig.defaultSyncPath(FabricLoader.getInstance().getGameDir());
        try {
            return VesperConfig.load(path);
        } catch (IOException | SyncFile.UnsupportedSchemaException | SyncFile.InvalidSyncFileException e) {
            LOG.log(Level.SEVERE, "Unable to load " + path + "; running with in-memory defaults", e);
            return VesperConfig.inMemory();
        }
    }

    public VesperConfig config() {
        return config;
    }

    public HudRenderer hudRenderer() {
        return hudRenderer;
    }

    public boolean hudVisible() {
        return hudVisible;
    }

    public long sessionSeconds() {
        return sessionTicks / 20L;
    }

    private void registerKeyBindings() {
        Map<String, dev.vesper.sync.KeyBinding> defaults = Defaults.defaultHotkeys();
        for (String action : ACTIONS) {
            dev.vesper.sync.KeyBinding syncBinding = config.hotkey(action);
            String keyId = syncBinding != null ? syncBinding.key : null;
            if (keyId == null || keyId.isBlank()) {
                dev.vesper.sync.KeyBinding def = defaults.get(action);
                keyId = def == null ? dev.vesper.sync.KeyBinding.UNKNOWN_KEY : def.key;
            }
            KeyBinding mcBinding = new KeyBinding(
                    "key.vesper." + action,
                    InputUtil.Type.KEYSYM,
                    GLFW.GLFW_KEY_UNKNOWN,
                    CATEGORY
            );
            mcBinding.setBoundKey(resolveKey(keyId));
            KeyBindingHelper.registerKeyBinding(mcBinding);
            actionBindings.put(action, mcBinding);
        }
    }

    private static InputUtil.Key resolveKey(String keyId) {
        if (keyId == null || keyId.isBlank() || dev.vesper.sync.KeyBinding.UNKNOWN_KEY.equals(keyId)) {
            return InputUtil.UNKNOWN_KEY;
        }
        try {
            InputUtil.Key key = InputUtil.fromTranslationKey(keyId);
            return key == null ? InputUtil.UNKNOWN_KEY : key;
        } catch (RuntimeException e) {
            return InputUtil.UNKNOWN_KEY;
        }
    }

    /** Apply a changed binding from the mod menu to the live keybinding. */
    public void setActionKey(String actionId, dev.vesper.sync.KeyBinding binding) {
        KeyBinding mcBinding = actionBindings.get(actionId);
        if (mcBinding == null || binding == null) {
            return;
        }
        mcBinding.setBoundKey(resolveKey(binding.key));
        KeyBinding.updateKeysByCode();
    }

    private void onEndTick(MinecraftClient client) {
        if (config == null) {
            return;
        }
        tickCounter++;
        if (client.player != null && client.world != null) {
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

        handleActionKeys(client);
        updateZoom(client);
        applyToggleSprint(client);
        applyGraphicsIfChanged();
        applyFullbright(client, config.featureEnabled(Ids.Feature.FULLBRIGHT));
    }

    private void handleActionKeys(MinecraftClient client) {
        if (client.currentScreen != null) {
            for (KeyBinding kb : actionBindings.values()) {
                while (kb.wasPressed()) {
                    // Consume pending presses while a screen owns input.
                }
            }
            return;
        }

        KeyBinding openMenu = actionBindings.get(Ids.Action.OPEN_MOD_MENU);
        if (openMenu != null && openMenu.wasPressed()) {
            client.setScreen(new VesperModMenuScreen(this));
            return;
        }
        KeyBinding openEditor = actionBindings.get(Ids.Action.OPEN_HUD_EDITOR);
        if (openEditor != null && openEditor.wasPressed()) {
            client.setScreen(new HudEditorScreen(this));
            return;
        }
        KeyBinding toggleHud = actionBindings.get(Ids.Action.TOGGLE_HUD);
        if (toggleHud != null && toggleHud.wasPressed()) {
            hudVisible = !hudVisible;
            sendActionbar(client, "Vesper HUD: " + (hudVisible ? "ON" : "OFF"), hudVisible);
        }
        KeyBinding toggleSprint = actionBindings.get(Ids.Action.TOGGLE_SPRINT);
        if (toggleSprint != null && toggleSprint.wasPressed()) {
            config.toggleFeature(Ids.Feature.TOGGLE_SPRINT);
            boolean sprintOn = config.featureEnabled(Ids.Feature.TOGGLE_SPRINT);
            sendActionbar(client, "Vesper Toggle Sprint: " + (sprintOn ? "ON" : "OFF"), sprintOn);
        }
        KeyBinding fullbright = actionBindings.get(Ids.Action.FULLBRIGHT);
        if (fullbright != null && fullbright.wasPressed()) {
            config.toggleFeature(Ids.Feature.FULLBRIGHT);
            boolean on = config.featureEnabled(Ids.Feature.FULLBRIGHT);
            applyFullbright(client, on);
            sendActionbar(client, "Vesper Fullbright: " + (on ? "ON" : "OFF"), on);
        }
    }

    private void sendActionbar(MinecraftClient client, String message, boolean active) {
        if (client.player != null) {
            Theme theme = config.theme();
            int color = active ? VesperTheme.success(theme) : VesperTheme.textSecondary(theme);
            client.player.sendMessage(
                    Text.literal(message).styled(style -> style.withColor(VesperTheme.rgb(color))),
                    true
            );
        }
    }

    private void updateZoom(MinecraftClient client) {
        KeyBinding zoomKey = actionBindings.get(Ids.Action.ZOOM);
        boolean wanted = zoomKey != null
                && zoomKey.isPressed()
                && config.featureEnabled(Ids.Feature.ZOOM)
                && client.currentScreen == null
                && client.player != null;
        if (wanted == zoomHeld) {
            return;
        }
        zoomHeld = wanted;
        if (wanted) {
            preZoomFov = client.options.getFov().getValue();
            client.options.getFov().setValue(Math.min(preZoomFov, 30));
        } else {
            client.options.getFov().setValue(preZoomFov);
        }
    }

    private void applyToggleSprint(MinecraftClient client) {
        if (!config.featureEnabled(Ids.Feature.TOGGLE_SPRINT)
                || client.player == null
                || client.currentScreen != null) {
            return;
        }
        if (client.options.forwardKey.isPressed() && !client.options.sneakKey.isPressed()) {
            client.player.setSprinting(true);
        }
    }

    public void applyGraphicsIfChanged() {
        MinecraftClient client = MinecraftClient.getInstance();
        if (client == null || config == null) {
            return;
        }
        GraphicsSettings graphics = config.graphics();
        if (graphics.equals(appliedGraphics)) {
            return;
        }
        if (baseViewDistance <= 0) {
            baseViewDistance = client.options.getViewDistance().getValue();
        }
        int fps = graphics.fpsLimit <= 0 ? 260 : Math.max(10, Math.min(260, graphics.fpsLimit));
        client.options.getMaxFps().setValue(fps);
        client.options.getEnableVsync().setValue(graphics.vsync);
        int target = (int) Math.round(baseViewDistance * graphics.renderDistanceMultiplier);
        target = Math.max(2, Math.min(32, target));
        client.options.getViewDistance().setValue(target);
        appliedGraphics = graphics.copy();
    }

    private void applyFullbright(MinecraftClient client, boolean enabled) {
        if (client == null) {
            return;
        }
        if (enabled == fullbrightApplied) {
            return;
        }
        if (enabled) {
            savedGamma = client.options.getGamma().getValue();
            client.options.getGamma().setValue(1.0);
        } else {
            client.options.getGamma().setValue(savedGamma);
        }
        fullbrightApplied = enabled;
    }

    /** Convenience for screens to reopen themselves through the client. */
    public void openMenu() {
        MinecraftClient client = MinecraftClient.getInstance();
        if (client != null) {
            client.setScreen(new VesperModMenuScreen(this));
        }
    }
}
