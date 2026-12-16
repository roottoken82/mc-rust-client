package dev.vesper.mojmap;

import com.mojang.blaze3d.platform.InputConstants;
import dev.vesper.sync.GraphicsSettings;
import dev.vesper.sync.Ids;
import dev.vesper.sync.KeyConflict;
import dev.vesper.sync.SyncPayload;
import dev.vesper.sync.Theme;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import org.lwjgl.glfw.GLFW;

/** Mojmap mod menu used by the Forge and NeoForge adapters. */
public final class MojmapModMenuScreen extends Screen {
    private static final int PANEL_W = 430;
    private static final int PANEL_H = 224;

    private final MojmapClient mod;
    private final Map<String, Button> featureButtons = new LinkedHashMap<>();
    private final Map<String, Button> keyButtons = new LinkedHashMap<>();

    private int panelX;
    private int panelY;
    private int geomY1;
    private int geomY2;
    private Button vsyncButton;
    private String rebindingAction;

    public MojmapModMenuScreen(MojmapClient mod) {
        super(Component.translatable("screen.vesper.menu"));
        this.mod = mod;
    }

    @Override
    protected void init() {
        featureButtons.clear();
        keyButtons.clear();
        panelX = Math.max(8, (width - PANEL_W) / 2);
        panelY = Math.max(8, (height - PANEL_H) / 2);
        geomY1 = panelY + 152;
        geomY2 = panelY + 174;

        List<String> features = new ArrayList<>(List.of(
                Ids.Feature.ZOOM,
                Ids.Feature.CPS,
                Ids.Feature.TOGGLE_SPRINT,
                Ids.Feature.FULLBRIGHT,
                Ids.Feature.CLEAR_GLASS
        ));
        for (String id : mod.config().features().keySet()) {
            if (!features.contains(id)) {
                features.add(id);
            }
        }
        int featureY = panelY + 28;
        for (int i = 0; i < features.size(); i++) {
            String featureId = features.get(i);
            Button button = Button.builder(featureLabel(featureId), b -> {
                mod.config().toggleFeature(featureId);
                refreshLabels();
            }).bounds(panelX + 8, featureY + i * 20, 128, 18).build();
            featureButtons.put(featureId, button);
            addRenderableWidget(button);
        }

        int keyY = panelY + 28;
        for (int i = 0; i < MojmapClient.ACTIONS.size(); i++) {
            String action = MojmapClient.ACTIONS.get(i);
            Button button = Button.builder(keyLabel(action), b -> {
                rebindingAction = action;
                refreshLabels();
            }).bounds(panelX + 146, keyY + i * 20, 276, 18).build();
            keyButtons.put(action, button);
            addRenderableWidget(button);
        }

        addRenderableWidget(Button.builder(Component.literal("-"), b -> adjustFps(-15))
                .bounds(panelX + 8, geomY1, 20, 18).build());
        addRenderableWidget(Button.builder(Component.literal("+"), b -> adjustFps(15))
                .bounds(panelX + 104, geomY1, 20, 18).build());
        vsyncButton = Button.builder(vsyncLabel(), b -> {
            GraphicsSettings g = mod.config().graphics();
            mod.config().setGraphics(new GraphicsSettings(g.fpsLimit, !g.vsync, g.renderDistanceMultiplier));
            refreshLabels();
        }).bounds(panelX + 146, geomY1, 128, 18).build();
        addRenderableWidget(vsyncButton);
        addRenderableWidget(Button.builder(
                Component.literal("HUD Editor"),
                b -> minecraft.setScreen(new MojmapHudEditorScreen(mod))
        ).bounds(panelX + 276, geomY1, 146, 18).build());

        addRenderableWidget(Button.builder(Component.literal("-"), b -> adjustRender(-0.1f))
                .bounds(panelX + 8, geomY2, 20, 18).build());
        addRenderableWidget(Button.builder(Component.literal("+"), b -> adjustRender(0.1f))
                .bounds(panelX + 150, geomY2, 20, 18).build());
        addRenderableWidget(Button.builder(Component.literal("Done"), b -> onClose())
                .bounds(panelX + 276, geomY2, 146, 18).build());
        refreshLabels();
    }

    private void adjustFps(int delta) {
        GraphicsSettings g = mod.config().graphics();
        int current = g.fpsLimit <= 0 ? 260 : g.fpsLimit;
        int next = Math.max(10, Math.min(260, current + delta));
        mod.config().setGraphics(new GraphicsSettings(next, g.vsync, g.renderDistanceMultiplier));
        refreshLabels();
    }

    private void adjustRender(float delta) {
        GraphicsSettings g = mod.config().graphics();
        float next = Math.round((g.renderDistanceMultiplier + delta) * 100.0f) / 100.0f;
        next = Math.max(0.5f, Math.min(1.0f, next));
        mod.config().setGraphics(new GraphicsSettings(g.fpsLimit, g.vsync, next));
        refreshLabels();
    }

    private Component featureLabel(String id) {
        boolean on = mod.config().featureEnabled(id);
        return Component.literal(featureName(id) + ": " + (on ? "ON" : "OFF"));
    }

    private Component keyLabel(String action) {
        if (action.equals(rebindingAction)) {
            return Component.literal(actionName(action) + ": press a key (ESC cancels)");
        }
        return Component.literal(actionName(action) + ": " + formatBinding(mod.config().hotkey(action)));
    }

    private Component vsyncLabel() {
        return Component.literal("VSync: " + (mod.config().graphics().vsync ? "ON" : "OFF"));
    }

    private void refreshLabels() {
        for (Map.Entry<String, Button> e : featureButtons.entrySet()) {
            e.getValue().setMessage(featureLabel(e.getKey()));
        }
        for (Map.Entry<String, Button> e : keyButtons.entrySet()) {
            e.getValue().setMessage(keyLabel(e.getKey()));
        }
        if (vsyncButton != null) {
            vsyncButton.setMessage(vsyncLabel());
        }
    }

    private static String featureName(String id) {
        return switch (id) {
            case Ids.Feature.ZOOM -> "Zoom";
            case Ids.Feature.CPS -> "CPS Counter";
            case Ids.Feature.TOGGLE_SPRINT -> "Toggle Sprint";
            case Ids.Feature.FULLBRIGHT -> "Fullbright";
            case Ids.Feature.CLEAR_GLASS -> "Clear Glass";
            default -> id;
        };
    }

    private static String actionName(String id) {
        return switch (id) {
            case Ids.Action.ZOOM -> "Zoom";
            case Ids.Action.OPEN_MOD_MENU -> "Mod Menu";
            case Ids.Action.TOGGLE_HUD -> "Toggle HUD";
            case Ids.Action.OPEN_HUD_EDITOR -> "HUD Editor";
            case Ids.Action.TOGGLE_SPRINT -> "Toggle Sprint";
            case Ids.Action.FULLBRIGHT -> "Fullbright";
            default -> id;
        };
    }

    private static String formatBinding(dev.vesper.sync.KeyBinding binding) {
        if (binding == null || binding.key == null || dev.vesper.sync.KeyBinding.UNKNOWN_KEY.equals(binding.key)) {
            return "unbound";
        }
        String key = binding.key;
        if (key.startsWith("key.keyboard.")) {
            key = key.substring("key.keyboard.".length());
        } else if (key.startsWith("key.mouse.")) {
            key = "mouse " + key.substring("key.mouse.".length());
        }
        if (binding.modifiers == null || binding.modifiers.isEmpty()) {
            return key;
        }
        return String.join("+", binding.modifiers) + "+" + key;
    }

    @Override
    public boolean keyPressed(int keyCode, int scanCode, int modifiers) {
        if (rebindingAction != null) {
            if (keyCode == GLFW.GLFW_KEY_ESCAPE) {
                rebindingAction = null;
                refreshLabels();
                return true;
            }
            InputConstants.Key key = InputConstants.getKey(keyCode, scanCode);
            String keyId = key.getName();
            if (keyId == null || dev.vesper.sync.KeyBinding.UNKNOWN_KEY.equals(keyId)) {
                return true;
            }
            List<String> mods = new ArrayList<>();
            if ((modifiers & GLFW.GLFW_MOD_CONTROL) != 0) mods.add("ctrl");
            if ((modifiers & GLFW.GLFW_MOD_SHIFT) != 0) mods.add("shift");
            if ((modifiers & GLFW.GLFW_MOD_ALT) != 0) mods.add("alt");
            dev.vesper.sync.KeyBinding binding = new dev.vesper.sync.KeyBinding(keyId, mods);
            String action = rebindingAction;
            rebindingAction = null;
            mod.config().setHotkey(action, binding);
            mod.setActionKey(action, binding);
            refreshLabels();
            return true;
        }
        if (keyCode == GLFW.GLFW_KEY_ESCAPE) {
            onClose();
            return true;
        }
        return super.keyPressed(keyCode, scanCode, modifiers);
    }

    @Override
    public void renderBackground(GuiGraphics graphics, int mouseX, int mouseY, float partialTick) {
        // The screen paints its own theme panel before widgets render.
    }

    @Override
    public void render(GuiGraphics graphics, int mouseX, int mouseY, float partialTick) {
        Theme theme = mod.config().theme();
        int textColor = MojmapTheme.text(theme);
        int secondary = MojmapTheme.textSecondary(theme);
        graphics.fill(0, 0, width, height, MojmapTheme.background(theme, 0.53f));
        graphics.fill(panelX, panelY, panelX + PANEL_W, panelY + PANEL_H, MojmapTheme.card(theme, 0.96f));
        graphics.fill(panelX, panelY, panelX + PANEL_W, panelY + 22, MojmapTheme.elevated(theme, 0.96f));
        graphics.fill(panelX + 1, panelY + 22, panelX + 142, panelY + PANEL_H - 1,
                MojmapTheme.sidebar(theme, 0.94f));
        drawAccentGradient(graphics, theme);
        graphics.renderOutline(panelX, panelY, PANEL_W, PANEL_H, MojmapTheme.border(theme));
        graphics.drawCenteredString(font, title, width / 2, panelY + 8, textColor);
        graphics.drawString(font, "Features", panelX + 8, panelY + 17, secondary, false);
        graphics.drawString(font, "Keybindings (click to rebind)", panelX + 146, panelY + 17, secondary, false);

        GraphicsSettings g = mod.config().graphics();
        graphics.drawString(font, "FPS: " + g.fpsLimit, panelX + 32, geomY1 + 5, textColor, false);
        graphics.drawString(
                font,
                String.format(Locale.ROOT, "Render: x%.2f", g.renderDistanceMultiplier),
                panelX + 32,
                geomY2 + 5,
                textColor,
                false
        );
        super.render(graphics, mouseX, mouseY, partialTick);
        drawRowStates(graphics, theme, mouseX, mouseY);

        List<KeyConflict> conflicts = SyncPayload.findKeyConflicts(mod.config().hotkeys());
        int warnY = Math.min(height - 12, panelY + PANEL_H + 14);
        if (!conflicts.isEmpty()) {
            StringBuilder sb = new StringBuilder("Key conflict: ");
            for (int i = 0; i < Math.min(2, conflicts.size()); i++) {
                if (i > 0) sb.append("; ");
                KeyConflict c = conflicts.get(i);
                sb.append(formatKeyId(c.key()));
                if (!c.modifiers().isEmpty()) {
                    sb.append(" [").append(String.join("+", c.modifiers())).append("]");
                }
                sb.append(" -> ").append(String.join(", ", c.actions()));
            }
            graphics.drawCenteredString(font, sb.toString(), width / 2, warnY, MojmapTheme.error(theme));
        } else if (rebindingAction != null) {
            graphics.drawCenteredString(
                    font,
                    "Press a key for " + actionName(rebindingAction) + " (ESC to cancel)",
                    width / 2,
                    warnY,
                    MojmapTheme.warning(theme)
            );
        }
    }

    private void drawAccentGradient(GuiGraphics graphics, Theme theme) {
        int start = MojmapTheme.accentStart(theme);
        int end = MojmapTheme.accentEnd(theme);
        for (int i = 0; i < PANEL_W; i++) {
            float t = PANEL_W <= 1 ? 0.0f : (float) i / (float) (PANEL_W - 1);
            graphics.fill(panelX + i, panelY, panelX + i + 1, panelY + 2,
                    MojmapTheme.blend(start, end, t));
        }
    }

    private void drawRowStates(GuiGraphics graphics, Theme theme, int mouseX, int mouseY) {
        int hoverColor = MojmapTheme.hover(theme);
        int featureY = panelY + 28;
        int featureIndex = 0;
        for (String ignored : featureButtons.keySet()) {
            int y = featureY + featureIndex * 20;
            if (mouseX >= panelX + 8 && mouseX <= panelX + 136 && mouseY >= y && mouseY <= y + 18) {
                graphics.renderOutline(panelX + 7, y - 1, 130, 20, hoverColor);
            }
            featureIndex++;
        }
        int keyY = panelY + 28;
        int keyIndex = 0;
        for (String action : keyButtons.keySet()) {
            int y = keyY + keyIndex * 20;
            if (action.equals(rebindingAction)) {
                graphics.fill(panelX + 142, y, panelX + 144, y + 18, MojmapTheme.selection(theme));
                graphics.renderOutline(panelX + 145, y - 1, 278, 20, MojmapTheme.focus(theme));
            } else if (mouseX >= panelX + 146 && mouseX <= panelX + 422
                    && mouseY >= y && mouseY <= y + 18) {
                graphics.renderOutline(panelX + 145, y - 1, 278, 20, hoverColor);
            }
            keyIndex++;
        }
    }

    private static String formatKeyId(String key) {
        if (key.startsWith("key.keyboard.")) {
            return key.substring("key.keyboard.".length());
        }
        return key;
    }
}
