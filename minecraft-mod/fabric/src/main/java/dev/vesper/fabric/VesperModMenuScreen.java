package dev.vesper.fabric;

import dev.vesper.sync.FeatureState;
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
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.widget.ButtonWidget;
import net.minecraft.client.util.InputUtil;
import net.minecraft.text.Text;
import org.lwjgl.glfw.GLFW;

/**
 * In-game Vesper mod menu: feature toggles, live key rebinding with conflict
 * detection, graphics controls and navigation to the HUD editor. All changes
 * mutate {@link dev.vesper.config.VesperConfig}, which auto-saves atomically.
 */
public final class VesperModMenuScreen extends Screen {
    private static final int PANEL_W = 430;
    private static final int PANEL_H = 224;

    private final VesperFabricClient mod;
    private final Map<String, ButtonWidget> featureButtons = new LinkedHashMap<>();
    private final Map<String, ButtonWidget> keyButtons = new LinkedHashMap<>();

    private int panelX;
    private int panelY;
    private int geomY1;
    private int geomY2;
    private ButtonWidget fpsMinus;
    private ButtonWidget fpsPlus;
    private ButtonWidget vsyncButton;
    private ButtonWidget renderMinus;
    private ButtonWidget renderPlus;
    private String rebindingAction;

    public VesperModMenuScreen(VesperFabricClient mod) {
        super(Text.translatable("screen.vesper.menu"));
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
            ButtonWidget button = ButtonWidget.builder(featureLabel(featureId), b -> {
                mod.config().toggleFeature(featureId);
                refreshLabels();
            }).dimensions(panelX + 8, featureY + i * 20, 128, 18).build();
            featureButtons.put(featureId, button);
            addDrawableChild(button);
        }

        int keyY = panelY + 28;
        for (int i = 0; i < VesperFabricClient.ACTIONS.size(); i++) {
            String action = VesperFabricClient.ACTIONS.get(i);
            ButtonWidget button = ButtonWidget.builder(keyLabel(action), b -> {
                rebindingAction = action;
                refreshLabels();
            }).dimensions(panelX + 146, keyY + i * 20, 276, 18).build();
            keyButtons.put(action, button);
            addDrawableChild(button);
        }

        fpsMinus = ButtonWidget.builder(Text.literal("-"), b -> adjustFps(-15))
                .dimensions(panelX + 8, geomY1, 20, 18).build();
        fpsPlus = ButtonWidget.builder(Text.literal("+"), b -> adjustFps(15))
                .dimensions(panelX + 104, geomY1, 20, 18).build();
        vsyncButton = ButtonWidget.builder(vsyncLabel(), b -> {
            GraphicsSettings g = mod.config().graphics();
            mod.config().setGraphics(new GraphicsSettings(g.fpsLimit, !g.vsync, g.renderDistanceMultiplier));
            refreshLabels();
        }).dimensions(panelX + 146, geomY1, 128, 18).build();
        ButtonWidget hudEditor = ButtonWidget.builder(
                Text.literal("HUD Editor"),
                b -> client.setScreen(new HudEditorScreen(mod))
        ).dimensions(panelX + 276, geomY1, 146, 18).build();

        renderMinus = ButtonWidget.builder(Text.literal("-"), b -> adjustRender(-0.1f))
                .dimensions(panelX + 8, geomY2, 20, 18).build();
        renderPlus = ButtonWidget.builder(Text.literal("+"), b -> adjustRender(0.1f))
                .dimensions(panelX + 150, geomY2, 20, 18).build();
        ButtonWidget done = ButtonWidget.builder(Text.literal("Done"), b -> close())
                .dimensions(panelX + 276, geomY2, 146, 18).build();

        addDrawableChild(fpsMinus);
        addDrawableChild(fpsPlus);
        addDrawableChild(vsyncButton);
        addDrawableChild(hudEditor);
        addDrawableChild(renderMinus);
        addDrawableChild(renderPlus);
        addDrawableChild(done);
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

    private Text featureLabel(String id) {
        boolean on = mod.config().featureEnabled(id);
        return Text.literal(featureName(id) + ": " + (on ? "ON" : "OFF"));
    }

    private Text keyLabel(String action) {
        if (action.equals(rebindingAction)) {
            return Text.literal(actionName(action) + ": press a key (ESC cancels)");
        }
        dev.vesper.sync.KeyBinding binding = mod.config().hotkey(action);
        return Text.literal(actionName(action) + ": " + formatBinding(binding));
    }

    private Text vsyncLabel() {
        return Text.literal("VSync: " + (mod.config().graphics().vsync ? "ON" : "OFF"));
    }

    private void refreshLabels() {
        for (Map.Entry<String, ButtonWidget> e : featureButtons.entrySet()) {
            e.getValue().setMessage(featureLabel(e.getKey()));
        }
        for (Map.Entry<String, ButtonWidget> e : keyButtons.entrySet()) {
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
        if (binding == null || binding.key == null) {
            return "unbound";
        }
        if (dev.vesper.sync.KeyBinding.UNKNOWN_KEY.equals(binding.key)) {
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
            InputUtil.Key key = InputUtil.fromKeyCode(keyCode, scanCode);
            String keyId = key.getTranslationKey();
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
            close();
            return true;
        }
        return super.keyPressed(keyCode, scanCode, modifiers);
    }

    @Override
    public void renderBackground(DrawContext context, int mouseX, int mouseY, float delta) {
        // The screen paints its own theme panel before widgets render.
    }

    @Override
    public void render(DrawContext context, int mouseX, int mouseY, float delta) {
        Theme theme = mod.config().theme();
        int textColor = VesperTheme.text(theme);
        int secondary = VesperTheme.textSecondary(theme);
        context.fill(0, 0, width, height, VesperTheme.background(theme, 0.53f));
        context.fill(panelX, panelY, panelX + PANEL_W, panelY + PANEL_H, VesperTheme.card(theme, 0.96f));
        context.fill(panelX, panelY, panelX + PANEL_W, panelY + 22, VesperTheme.elevated(theme, 0.96f));
        context.fill(panelX + 1, panelY + 22, panelX + 142, panelY + PANEL_H - 1,
                VesperTheme.sidebar(theme, 0.94f));
        drawAccentGradient(context, theme);
        context.drawBorder(panelX, panelY, PANEL_W, PANEL_H, VesperTheme.border(theme));
        context.drawCenteredTextWithShadow(textRenderer, title, width / 2, panelY + 8, textColor);
        context.drawTextWithShadow(textRenderer, "Features", panelX + 8, panelY + 17, secondary);
        context.drawTextWithShadow(textRenderer, "Keybindings (click to rebind)", panelX + 146, panelY + 17, secondary);

        GraphicsSettings g = mod.config().graphics();
        context.drawTextWithShadow(
                textRenderer,
                "FPS: " + g.fpsLimit,
                panelX + 32,
                geomY1 + 5,
                textColor
        );
        context.drawTextWithShadow(
                textRenderer,
                String.format(Locale.ROOT, "Render: x%.2f", g.renderDistanceMultiplier),
                panelX + 32,
                geomY2 + 5,
                textColor
        );

        super.render(context, mouseX, mouseY, delta);
        drawRowStates(context, theme, mouseX, mouseY);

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
            context.drawCenteredTextWithShadow(textRenderer, sb.toString(), width / 2, warnY,
                    VesperTheme.error(theme));
        } else if (rebindingAction != null) {
            context.drawCenteredTextWithShadow(
                    textRenderer,
                    "Press a key for " + actionName(rebindingAction) + " (ESC to cancel)",
                    width / 2,
                    warnY,
                    VesperTheme.warning(theme)
            );
        }
    }

    private void drawAccentGradient(DrawContext context, Theme theme) {
        int start = VesperTheme.accentStart(theme);
        int end = VesperTheme.accentEnd(theme);
        for (int i = 0; i < PANEL_W; i++) {
            float t = PANEL_W <= 1 ? 0.0f : (float) i / (float) (PANEL_W - 1);
            context.fill(panelX + i, panelY, panelX + i + 1, panelY + 2, VesperTheme.blend(start, end, t));
        }
    }

    private void drawRowStates(DrawContext context, Theme theme, int mouseX, int mouseY) {
        int hoverColor = VesperTheme.hover(theme);
        int featureY = panelY + 28;
        int featureIndex = 0;
        for (String ignored : featureButtons.keySet()) {
            int y = featureY + featureIndex * 20;
            if (mouseX >= panelX + 8 && mouseX <= panelX + 136 && mouseY >= y && mouseY <= y + 18) {
                context.drawBorder(panelX + 7, y - 1, 130, 20, hoverColor);
            }
            featureIndex++;
        }
        int keyY = panelY + 28;
        int keyIndex = 0;
        for (String action : keyButtons.keySet()) {
            int y = keyY + keyIndex * 20;
            if (action.equals(rebindingAction)) {
                context.fill(panelX + 142, y, panelX + 144, y + 18, VesperTheme.selection(theme));
                context.drawBorder(panelX + 145, y - 1, 278, 20, VesperTheme.focus(theme));
            } else if (mouseX >= panelX + 146 && mouseX <= panelX + 422
                    && mouseY >= y && mouseY <= y + 18) {
                context.drawBorder(panelX + 145, y - 1, 278, 20, hoverColor);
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
