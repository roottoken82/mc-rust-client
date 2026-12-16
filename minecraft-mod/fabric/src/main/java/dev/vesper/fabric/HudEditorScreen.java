package dev.vesper.fabric;

import dev.vesper.hud.HudElementModel;
import dev.vesper.sync.Anchor;
import dev.vesper.sync.HudElement;
import dev.vesper.sync.Ids;
import dev.vesper.sync.Rgba;
import dev.vesper.sync.Theme;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;
import java.util.function.Consumer;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.widget.ButtonWidget;
import net.minecraft.text.Text;
import org.lwjgl.glfw.GLFW;

/**
 * Drag-and-drop HUD editor: select elements directly on screen, drag to move
 * (normalized coordinates), scroll or +/- to scale, cycle anchor/colors, and
 * toggle visibility/background/border. Every edit persists through
 * {@link dev.vesper.config.VesperConfig}.
 */
public final class HudEditorScreen extends Screen {
    private final VesperFabricClient mod;
    private String selectedId;
    private String draggingId;
    private double lastMouseX;
    private double lastMouseY;

    private ButtonWidget enabledButton;
    private ButtonWidget backgroundButton;
    private ButtonWidget borderButton;
    private ButtonWidget anchorButton;
    private ButtonWidget colorButton;
    private ButtonWidget bgColorButton;
    private ButtonWidget scaleDownButton;
    private ButtonWidget scaleUpButton;
    private ButtonWidget addButton;
    private ButtonWidget doneButton;

    public HudEditorScreen(VesperFabricClient mod) {
        super(Text.translatable("screen.vesper.hud_editor"));
        this.mod = mod;
    }

    @Override
    protected void init() {
        int buttonW = 64;
        int gap = 4;
        int totalW = 5 * buttonW + 4 * gap;
        int x0 = Math.max(4, (width - totalW) / 2);
        int row1 = height - 44;
        int row2 = height - 22;

        enabledButton = addDrawableChild(ButtonWidget.builder(Text.literal("Visible"), b -> {
            modifySelected(h -> h.enabled = !h.enabled);
        }).dimensions(x0, row1, buttonW, 18).build());
        backgroundButton = addDrawableChild(ButtonWidget.builder(Text.literal("BG"), b -> {
            modifySelected(h -> h.background.enabled = !h.background.enabled);
        }).dimensions(x0 + (buttonW + gap), row1, buttonW, 18).build());
        borderButton = addDrawableChild(ButtonWidget.builder(Text.literal("Border"), b -> {
            modifySelected(h -> h.background.border = !h.background.border);
        }).dimensions(x0 + 2 * (buttonW + gap), row1, buttonW, 18).build());
        anchorButton = addDrawableChild(ButtonWidget.builder(Text.literal("Anchor"), b -> {
            modifySelected(h -> h.anchor = h.anchor.next());
        }).dimensions(x0 + 3 * (buttonW + gap), row1, buttonW, 18).build());
        colorButton = addDrawableChild(ButtonWidget.builder(Text.literal("Color"), b -> {
            cycleTextColor();
        }).dimensions(x0 + 4 * (buttonW + gap), row1, buttonW, 18).build());

        bgColorButton = addDrawableChild(ButtonWidget.builder(Text.literal("BG Color"), b -> {
            cycleBackgroundColor();
        }).dimensions(x0, row2, buttonW, 18).build());
        scaleDownButton = addDrawableChild(ButtonWidget.builder(Text.literal("Scale -"), b -> {
            modifySelected(h -> h.scale = clampScale(h.scale - 0.1f));
        }).dimensions(x0 + (buttonW + gap), row2, buttonW, 18).build());
        scaleUpButton = addDrawableChild(ButtonWidget.builder(Text.literal("Scale +"), b -> {
            modifySelected(h -> h.scale = clampScale(h.scale + 0.1f));
        }).dimensions(x0 + 2 * (buttonW + gap), row2, buttonW, 18).build());
        addButton = addDrawableChild(ButtonWidget.builder(Text.literal("Add Next"), b -> {
            addMissingElement();
        }).dimensions(x0 + 3 * (buttonW + gap), row2, buttonW, 18).build());
        doneButton = addDrawableChild(ButtonWidget.builder(Text.literal("Done"), b -> close())
                .dimensions(x0 + 4 * (buttonW + gap), row2, buttonW, 18).build());

        refreshLabels();
    }

    private void modifySelected(Consumer<HudElement> updater) {
        if (selectedId == null) {
            return;
        }
        mod.config().updateHudElement(selectedId, h -> {
            updater.accept(h);
            h.normalize();
            h.scale = clampScale(h.scale);
        });
        refreshLabels();
    }

    private void cycleTextColor() {
        if (selectedId == null) {
            return;
        }
        Rgba current = mod.config().hudElement(selectedId).color;
        Rgba[] palette = HudRenderer.textPalette();
        Rgba next = nextColor(palette, current);
        modifySelected(h -> h.color = next.copy());
    }

    private void cycleBackgroundColor() {
        if (selectedId == null) {
            return;
        }
        Rgba current = mod.config().hudElement(selectedId).background.color;
        Rgba[] palette = HudRenderer.backgroundPalette();
        Rgba next = nextColor(palette, current);
        modifySelected(h -> h.background.color = next.copy());
    }

    private static Rgba nextColor(Rgba[] palette, Rgba current) {
        int best = -1;
        if (current != null) {
            for (int i = 0; i < palette.length; i++) {
                if (palette[i].equals(current)) {
                    best = i;
                    break;
                }
            }
        }
        return palette[(best + 1) % palette.length];
    }

    private static float clampScale(float scale) {
        return Math.max(HudElementModel.MIN_SCALE, Math.min(HudElementModel.MAX_SCALE, scale));
    }

    private static float clamp01(float v) {
        return Math.max(0.0f, Math.min(1.0f, v));
    }

    private void addMissingElement() {
        for (String id : Ids.Hud.ALL) {
            if (!mod.config().hud().containsKey(id)) {
                HudElement element = new HudElement();
                element.x = 0.5f;
                element.y = 0.5f;
                element.anchor = Anchor.CENTER;
                mod.config().setHudElement(id, element);
                selectedId = id;
                refreshLabels();
                return;
            }
        }
    }

    private void refreshLabels() {
        if (selectedId == null) {
            enabledButton.setMessage(Text.literal("Visible"));
            backgroundButton.setMessage(Text.literal("BG"));
            borderButton.setMessage(Text.literal("Border"));
            anchorButton.setMessage(Text.literal("Anchor"));
            colorButton.setMessage(Text.literal("Color"));
            bgColorButton.setMessage(Text.literal("BG Color"));
            return;
        }
        HudElement h = mod.config().hudElement(selectedId);
        if (h == null) {
            return;
        }
        enabledButton.setMessage(Text.literal(h.enabled ? "Visible: ON" : "Visible: OFF"));
        backgroundButton.setMessage(Text.literal(h.background.enabled ? "BG: ON" : "BG: OFF"));
        borderButton.setMessage(Text.literal(h.background.border ? "Border: ON" : "Border: OFF"));
        anchorButton.setMessage(Text.literal("Anchor: " + shortAnchor(h.anchor)));
        colorButton.setMessage(Text.literal("Color"));
        bgColorButton.setMessage(Text.literal("BG Color"));
    }

    private static String shortAnchor(Anchor anchor) {
        return switch (anchor) {
            case TOP_LEFT -> "TL";
            case TOP_RIGHT -> "TR";
            case BOTTOM_LEFT -> "BL";
            case BOTTOM_RIGHT -> "BR";
            case CENTER -> "C";
        };
    }

    private HudRenderer.Layout layoutFor(String id, HudElement element) {
        String text = mod.hudRenderer().contentFor(client, id);
        return mod.hudRenderer().computeLayout(client, element, text);
    }

    @Override
    public void renderBackground(DrawContext context, int mouseX, int mouseY, float delta) {
        // The editor paints its own dim layer before widgets render.
    }

    @Override
    public void render(DrawContext context, int mouseX, int mouseY, float delta) {
        Theme theme = mod.config().theme();
        int textColor = VesperTheme.text(theme);
        int secondary = VesperTheme.textSecondary(theme);
        context.fill(0, 0, width, height, VesperTheme.background(theme, 0.59f));
        context.fill(0, 0, width, 34, VesperTheme.elevated(theme, 0.92f));
        context.fill(0, 34, width, 35, VesperTheme.border(theme));
        drawAccentGradient(context, theme);
        context.drawCenteredTextWithShadow(textRenderer, title, width / 2, 8, textColor);
        context.drawTextWithShadow(
                textRenderer,
                "Drag to move | Scroll to scale | Arrow keys nudge | Click an element",
                8,
                20,
                secondary
        );
        context.drawTextWithShadow(
                textRenderer,
                "Selected: " + (selectedId == null ? "none" : selectedId),
                panelInfoX(),
                26,
                secondary
        );

        Map<String, HudElement> hud = mod.config().hud();
        for (Map.Entry<String, HudElement> entry : hud.entrySet()) {
            mod.hudRenderer().drawPreview(
                    context,
                    client,
                    entry.getKey(),
                    entry.getValue(),
                    entry.getKey().equals(selectedId)
            );
        }

        if (selectedId != null) {
            HudElement h = hud.get(selectedId);
            if (h != null) {
                String info = String.format(
                        Locale.ROOT,
                        "%s  pos %.3f, %.3f  scale %.2f  anchor %s  bg %s",
                        selectedId,
                        h.x,
                        h.y,
                        h.scale,
                        h.anchor.jsonName(),
                        h.background.enabled ? "on" : "off"
                );
                context.drawCenteredTextWithShadow(textRenderer, info, width / 2, height - 58,
                        VesperTheme.selection(theme));
            }
        }
        super.render(context, mouseX, mouseY, delta);
    }

    private int panelInfoX() {
        return 8;
    }

    private void drawAccentGradient(DrawContext context, Theme theme) {
        int start = VesperTheme.accentStart(theme);
        int end = VesperTheme.accentEnd(theme);
        for (int i = 0; i < width; i++) {
            float t = width <= 1 ? 0.0f : (float) i / (float) (width - 1);
            context.fill(i, 35, i + 1, 37, VesperTheme.blend(start, end, t));
        }
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        if (super.mouseClicked(mouseX, mouseY, button)) {
            return true;
        }
        if (button == GLFW.GLFW_MOUSE_BUTTON_LEFT) {
            String found = null;
            for (Map.Entry<String, HudElement> entry : mod.config().hud().entrySet()) {
                HudRenderer.Layout layout = layoutFor(entry.getKey(), entry.getValue());
                if (layout.contains(mouseX, mouseY)) {
                    found = entry.getKey();
                }
            }
            selectedId = found;
            if (found != null) {
                draggingId = found;
                lastMouseX = mouseX;
                lastMouseY = mouseY;
                refreshLabels();
                return true;
            }
            refreshLabels();
            return true;
        }
        return false;
    }

    @Override
    public boolean mouseDragged(double mouseX, double mouseY, int button, double deltaX, double deltaY) {
        if (draggingId != null && button == GLFW.GLFW_MOUSE_BUTTON_LEFT) {
            double dx = mouseX - lastMouseX;
            double dy = mouseY - lastMouseY;
            lastMouseX = mouseX;
            lastMouseY = mouseY;
            double sw = Math.max(1.0, client.getWindow().getScaledWidth());
            double sh = Math.max(1.0, client.getWindow().getScaledHeight());
            String id = draggingId;
            mod.config().updateHudElement(id, h -> {
                h.x = clamp01((float) (h.x + dx / sw));
                h.y = clamp01((float) (h.y + dy / sh));
            });
            return true;
        }
        return super.mouseDragged(mouseX, mouseY, button, deltaX, deltaY);
    }

    @Override
    public boolean mouseReleased(double mouseX, double mouseY, int button) {
        if (draggingId != null && button == GLFW.GLFW_MOUSE_BUTTON_LEFT) {
            draggingId = null;
            return true;
        }
        return super.mouseReleased(mouseX, mouseY, button);
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double horizontalAmount, double verticalAmount) {
        if (selectedId != null && verticalAmount != 0.0) {
            float delta = (float) Math.signum(verticalAmount) * 0.1f;
            modifySelected(h -> h.scale = clampScale(h.scale + delta));
            return true;
        }
        return super.mouseScrolled(mouseX, mouseY, horizontalAmount, verticalAmount);
    }

    @Override
    public boolean keyPressed(int keyCode, int scanCode, int modifiers) {
        if (keyCode == GLFW.GLFW_KEY_ESCAPE) {
            close();
            return true;
        }
        if (selectedId != null) {
            float step = (modifiers & GLFW.GLFW_MOD_SHIFT) != 0 ? 0.05f : 0.01f;
            switch (keyCode) {
                case GLFW.GLFW_KEY_LEFT -> {
                    modifySelected(h -> h.x = clamp01(h.x - step));
                    return true;
                }
                case GLFW.GLFW_KEY_RIGHT -> {
                    modifySelected(h -> h.x = clamp01(h.x + step));
                    return true;
                }
                case GLFW.GLFW_KEY_UP -> {
                    modifySelected(h -> h.y = clamp01(h.y - step));
                    return true;
                }
                case GLFW.GLFW_KEY_DOWN -> {
                    modifySelected(h -> h.y = clamp01(h.y + step));
                    return true;
                }
                default -> {
                }
            }
        }
        return super.keyPressed(keyCode, scanCode, modifiers);
    }
}
