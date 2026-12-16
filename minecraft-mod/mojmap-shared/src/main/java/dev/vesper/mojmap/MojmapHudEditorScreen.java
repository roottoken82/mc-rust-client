package dev.vesper.mojmap;

import dev.vesper.hud.HudElementModel;
import dev.vesper.sync.Anchor;
import dev.vesper.sync.HudElement;
import dev.vesper.sync.Ids;
import dev.vesper.sync.Rgba;
import dev.vesper.sync.Theme;
import java.util.Locale;
import java.util.Map;
import java.util.function.Consumer;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import org.lwjgl.glfw.GLFW;

/** Drag-and-drop HUD editor for the Forge and NeoForge adapters. */
public final class MojmapHudEditorScreen extends Screen {
    private final MojmapClient mod;
    private String selectedId;
    private String draggingId;
    private double lastMouseX;
    private double lastMouseY;

    private Button enabledButton;
    private Button backgroundButton;
    private Button borderButton;
    private Button anchorButton;
    private Button colorButton;
    private Button bgColorButton;
    private Button scaleDownButton;
    private Button scaleUpButton;
    private Button addButton;
    private Button doneButton;

    public MojmapHudEditorScreen(MojmapClient mod) {
        super(Component.translatable("screen.vesper.hud_editor"));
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

        enabledButton = addRenderableWidget(Button.builder(Component.literal("Visible"), b -> {
            modifySelected(h -> h.enabled = !h.enabled);
        }).bounds(x0, row1, buttonW, 18).build());
        backgroundButton = addRenderableWidget(Button.builder(Component.literal("BG"), b -> {
            modifySelected(h -> h.background.enabled = !h.background.enabled);
        }).bounds(x0 + (buttonW + gap), row1, buttonW, 18).build());
        borderButton = addRenderableWidget(Button.builder(Component.literal("Border"), b -> {
            modifySelected(h -> h.background.border = !h.background.border);
        }).bounds(x0 + 2 * (buttonW + gap), row1, buttonW, 18).build());
        anchorButton = addRenderableWidget(Button.builder(Component.literal("Anchor"), b -> {
            modifySelected(h -> h.anchor = h.anchor.next());
        }).bounds(x0 + 3 * (buttonW + gap), row1, buttonW, 18).build());
        colorButton = addRenderableWidget(Button.builder(Component.literal("Color"), b -> cycleTextColor())
                .bounds(x0 + 4 * (buttonW + gap), row1, buttonW, 18).build());

        bgColorButton = addRenderableWidget(Button.builder(Component.literal("BG Color"), b -> cycleBackgroundColor())
                .bounds(x0, row2, buttonW, 18).build());
        scaleDownButton = addRenderableWidget(Button.builder(Component.literal("Scale -"), b -> {
            modifySelected(h -> h.scale = clampScale(h.scale - 0.1f));
        }).bounds(x0 + (buttonW + gap), row2, buttonW, 18).build());
        scaleUpButton = addRenderableWidget(Button.builder(Component.literal("Scale +"), b -> {
            modifySelected(h -> h.scale = clampScale(h.scale + 0.1f));
        }).bounds(x0 + 2 * (buttonW + gap), row2, buttonW, 18).build());
        addButton = addRenderableWidget(Button.builder(Component.literal("Add Next"), b -> addMissingElement())
                .bounds(x0 + 3 * (buttonW + gap), row2, buttonW, 18).build());
        doneButton = addRenderableWidget(Button.builder(Component.literal("Done"), b -> onClose())
                .bounds(x0 + 4 * (buttonW + gap), row2, buttonW, 18).build());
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
        Rgba next = nextColor(MojmapHudRenderer.textPalette(), current);
        modifySelected(h -> h.color = next.copy());
    }

    private void cycleBackgroundColor() {
        if (selectedId == null) {
            return;
        }
        Rgba current = mod.config().hudElement(selectedId).background.color;
        Rgba next = nextColor(MojmapHudRenderer.backgroundPalette(), current);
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
            enabledButton.setMessage(Component.literal("Visible"));
            backgroundButton.setMessage(Component.literal("BG"));
            borderButton.setMessage(Component.literal("Border"));
            anchorButton.setMessage(Component.literal("Anchor"));
            colorButton.setMessage(Component.literal("Color"));
            bgColorButton.setMessage(Component.literal("BG Color"));
            return;
        }
        HudElement h = mod.config().hudElement(selectedId);
        if (h == null) {
            return;
        }
        enabledButton.setMessage(Component.literal(h.enabled ? "Visible: ON" : "Visible: OFF"));
        backgroundButton.setMessage(Component.literal(h.background.enabled ? "BG: ON" : "BG: OFF"));
        borderButton.setMessage(Component.literal(h.background.border ? "Border: ON" : "Border: OFF"));
        anchorButton.setMessage(Component.literal("Anchor: " + shortAnchor(h.anchor)));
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

    private MojmapHudRenderer.Layout layoutFor(String id, HudElement element) {
        String text = mod.hudRenderer().contentFor(minecraft, id);
        return mod.hudRenderer().computeLayout(minecraft, element, text);
    }

    @Override
    public void renderBackground(GuiGraphics graphics, int mouseX, int mouseY, float partialTick) {
        // The editor paints its own dim layer before widgets render.
    }

    @Override
    public void render(GuiGraphics graphics, int mouseX, int mouseY, float partialTick) {
        Theme theme = mod.config().theme();
        int textColor = MojmapTheme.text(theme);
        int secondary = MojmapTheme.textSecondary(theme);
        graphics.fill(0, 0, width, height, MojmapTheme.background(theme, 0.59f));
        graphics.fill(0, 0, width, 34, MojmapTheme.elevated(theme, 0.92f));
        graphics.fill(0, 34, width, 35, MojmapTheme.border(theme));
        drawAccentGradient(graphics, theme);
        graphics.drawCenteredString(font, title, width / 2, 8, textColor);
        graphics.drawString(
                font,
                "Drag to move | Scroll to scale | Arrow keys nudge | Click an element",
                8,
                20,
                secondary,
                false
        );
        graphics.drawString(
                font,
                "Selected: " + (selectedId == null ? "none" : selectedId),
                8,
                26,
                secondary,
                false
        );

        Map<String, HudElement> hud = mod.config().hud();
        for (Map.Entry<String, HudElement> entry : hud.entrySet()) {
            mod.hudRenderer().drawPreview(
                    graphics,
                    minecraft,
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
                graphics.drawCenteredString(font, info, width / 2, height - 58,
                        MojmapTheme.selection(theme));
            }
        }
        super.render(graphics, mouseX, mouseY, partialTick);
    }

    private void drawAccentGradient(GuiGraphics graphics, Theme theme) {
        int start = MojmapTheme.accentStart(theme);
        int end = MojmapTheme.accentEnd(theme);
        for (int i = 0; i < width; i++) {
            float t = width <= 1 ? 0.0f : (float) i / (float) (width - 1);
            graphics.fill(i, 35, i + 1, 37, MojmapTheme.blend(start, end, t));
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
                MojmapHudRenderer.Layout layout = layoutFor(entry.getKey(), entry.getValue());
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
    public boolean mouseDragged(double mouseX, double mouseY, int button, double dragX, double dragY) {
        if (draggingId != null && button == GLFW.GLFW_MOUSE_BUTTON_LEFT) {
            double dx = mouseX - lastMouseX;
            double dy = mouseY - lastMouseY;
            lastMouseX = mouseX;
            lastMouseY = mouseY;
            double sw = Math.max(1.0, minecraft.getWindow().getGuiScaledWidth());
            double sh = Math.max(1.0, minecraft.getWindow().getGuiScaledHeight());
            String id = draggingId;
            mod.config().updateHudElement(id, h -> {
                h.x = clamp01((float) (h.x + dx / sw));
                h.y = clamp01((float) (h.y + dy / sh));
            });
            return true;
        }
        return super.mouseDragged(mouseX, mouseY, button, dragX, dragY);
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
    public boolean mouseScrolled(double mouseX, double mouseY, double scrollX, double scrollY) {
        if (selectedId != null && scrollY != 0.0) {
            float delta = (float) Math.signum(scrollY) * 0.1f;
            modifySelected(h -> h.scale = clampScale(h.scale + delta));
            return true;
        }
        return super.mouseScrolled(mouseX, mouseY, scrollX, scrollY);
    }

    @Override
    public boolean keyPressed(int keyCode, int scanCode, int modifiers) {
        if (keyCode == GLFW.GLFW_KEY_ESCAPE) {
            onClose();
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
