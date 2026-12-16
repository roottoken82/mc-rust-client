package dev.vesper.fabric;

import dev.vesper.sync.HudElement;
import dev.vesper.sync.Ids;
import dev.vesper.sync.Rgba;
import dev.vesper.sync.Theme;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.Locale;
import java.util.Map;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.network.ClientPlayNetworkHandler;
import net.minecraft.client.network.ClientPlayerEntity;
import net.minecraft.client.network.PlayerListEntry;
import net.minecraft.client.render.RenderTickCounter;
import net.minecraft.client.util.math.MatrixStack;

/**
 * HUD renderer for the Fabric client. Renders every configured element and
 * supplies live values for FPS, coords, ping, CPS, clock, memory, speed,
 * direction and session playtime. Remaining ids show an honest
 * "not implemented" marker.
 */
public final class HudRenderer {
    private static final DateTimeFormatter CLOCK = DateTimeFormatter.ofPattern("HH:mm:ss");

    private final VesperFabricClient mod;

    public HudRenderer(VesperFabricClient mod) {
        this.mod = mod;
    }

    /** Called via Fabric {@code HudRenderCallback}. */
    public void render(DrawContext context, RenderTickCounter tickCounter) {
        MinecraftClient client = MinecraftClient.getInstance();
        if (client == null || client.player == null || client.world == null) {
            return;
        }
        if (!mod.hudVisible()) {
            return;
        }
        Map<String, HudElement> hud = mod.config().hud();
        for (Map.Entry<String, HudElement> entry : hud.entrySet()) {
            HudElement element = entry.getValue();
            if (element == null || !element.enabled) {
                continue;
            }
            drawElement(context, client, entry.getKey(), element, 1.0f, false);
        }
    }

    public String contentFor(MinecraftClient client, String id) {
        if (client == null) {
            return "not implemented";
        }
        ClientPlayerEntity player = client.player;
        return switch (id) {
            case Ids.Hud.FPS -> client.getCurrentFps() + " FPS";
            case Ids.Hud.COORDS -> player == null
                    ? "XYZ -"
                    : String.format(
                            Locale.ROOT,
                            "XYZ %.1f %.1f %.1f",
                            player.getX(),
                            player.getY(),
                            player.getZ()
                    );
            case Ids.Hud.PING -> {
                int ping = 0;
                if (client.getNetworkHandler() != null && player != null) {
                    ClientPlayNetworkHandler handler = client.getNetworkHandler();
                    PlayerListEntry entry = handler.getPlayerListEntry(player.getUuid());
                    ping = entry != null ? entry.getLatency() : 0;
                }
                yield "Ping " + ping + " ms";
            }
            case Ids.Hud.CPS -> "CPS " + ClickStats.leftCps() + " | " + ClickStats.rightCps();
            case Ids.Hud.CLOCK -> CLOCK.format(LocalTime.now());
            case Ids.Hud.MEMORY -> {
                Runtime rt = Runtime.getRuntime();
                long used = (rt.totalMemory() - rt.freeMemory()) / (1024L * 1024L);
                long max = rt.maxMemory() / (1024L * 1024L);
                yield "Mem " + used + "/" + max + " MB";
            }
            case Ids.Hud.SPEED -> {
                if (player == null) {
                    yield "Speed 0.0 b/s";
                }
                double vx = player.getVelocity().x;
                double vz = player.getVelocity().z;
                double bps = Math.sqrt(vx * vx + vz * vz) * 20.0;
                yield String.format(Locale.ROOT, "Speed %.1f b/s", bps);
            }
            case Ids.Hud.DIRECTION -> player == null
                    ? "Dir -"
                    : "Dir " + player.getHorizontalFacing().asString().toUpperCase(Locale.ROOT);
            case Ids.Hud.PLAYTIME -> "Playtime " + formatPlaytime(mod.sessionSeconds());
            default -> id + ": not implemented";
        };
    }

    private static String formatPlaytime(long seconds) {
        long h = seconds / 3600;
        long m = (seconds % 3600) / 60;
        long s = seconds % 60;
        return String.format(Locale.ROOT, "%02d:%02d:%02d", h, m, s);
    }

    /** Screen-space geometry for one HUD element, scaled for GUI units. */
    public static final class Layout {
        public final float boxX;
        public final float boxY;
        public final float boxW;
        public final float boxH;
        public final float textX;
        public final float textY;
        public final float scale;
        public final String text;

        Layout(float boxX, float boxY, float boxW, float boxH, float textX, float textY, float scale, String text) {
            this.boxX = boxX;
            this.boxY = boxY;
            this.boxW = boxW;
            this.boxH = boxH;
            this.textX = textX;
            this.textY = textY;
            this.scale = scale;
            this.text = text;
        }

        public boolean contains(double mx, double my) {
            return mx >= boxX && mx <= boxX + boxW && my >= boxY && my <= boxY + boxH;
        }
    }

    public Layout computeLayout(MinecraftClient client, HudElement element, String text) {
        int screenW = client.getWindow().getScaledWidth();
        int screenH = client.getWindow().getScaledHeight();
        float scale = Math.max(0.1f, element.scale);
        float textW = client.textRenderer.getWidth(text) * scale;
        float textH = 9.0f * scale;
        float pad = 2.0f * scale;
        float anchorX = element.x * screenW;
        float anchorY = element.y * screenH;
        float textX;
        float textY;
        switch (element.anchor) {
            case TOP_LEFT -> {
                textX = anchorX;
                textY = anchorY;
            }
            case TOP_RIGHT -> {
                textX = anchorX - textW;
                textY = anchorY;
            }
            case BOTTOM_LEFT -> {
                textX = anchorX;
                textY = anchorY - textH;
            }
            case BOTTOM_RIGHT -> {
                textX = anchorX - textW;
                textY = anchorY - textH;
            }
            case CENTER -> {
                textX = anchorX - textW / 2.0f;
                textY = anchorY - textH / 2.0f;
            }
            default -> {
                textX = anchorX;
                textY = anchorY;
            }
        }
        return new Layout(
                textX - pad,
                textY - pad,
                textW + 2.0f * pad,
                textH + 2.0f * pad,
                textX,
                textY,
                scale,
                text
        );
    }

    public void drawElement(
            DrawContext context,
            MinecraftClient client,
            String id,
            HudElement element,
            float alphaMul,
            boolean editor
    ) {
        String text = contentFor(client, id);
        Layout layout = computeLayout(client, element, text);
        drawWithLayout(context, client, element, layout, alphaMul);
    }

    public void drawPreview(
            DrawContext context,
            MinecraftClient client,
            String id,
            HudElement element,
            boolean selected
    ) {
        float alphaMul = element.enabled ? 1.0f : 0.4f;
        String text = contentFor(client, id);
        Layout layout = computeLayout(client, element, text);
        drawWithLayout(context, client, element, layout, alphaMul);
        if (selected) {
            Theme theme = mod.config().theme();
            context.drawBorder(
                    Math.round(layout.boxX) - 1,
                    Math.round(layout.boxY) - 1,
                    Math.round(layout.boxW) + 2,
                    Math.round(layout.boxH) + 2,
                    VesperTheme.focus(theme)
            );
        }
    }

    private void drawWithLayout(
            DrawContext context,
            MinecraftClient client,
            HudElement element,
            Layout layout,
            float alphaMul
    ) {
        int x1 = Math.round(layout.boxX);
        int y1 = Math.round(layout.boxY);
        int x2 = Math.round(layout.boxX + layout.boxW);
        int y2 = Math.round(layout.boxY + layout.boxH);
        if (element.background != null && element.background.enabled) {
            int bg = multiplyAlpha(element.background.color.argb(), alphaMul);
            float radius = element.background.radius;
            drawRoundedRect(context, x1, y1, x2, y2, radius, bg);
            if (element.background.border) {
                int border = multiplyAlpha(element.color.argb(), alphaMul);
                context.drawBorder(x1, y1, Math.max(1, x2 - x1), Math.max(1, y2 - y1), border);
            }
        }
        int textColor = multiplyAlpha(element.color.argb(), alphaMul);
        MatrixStack matrices = context.getMatrices();
        matrices.push();
        matrices.translate(layout.textX, layout.textY, 0.0f);
        matrices.scale(layout.scale, layout.scale, 1.0f);
        context.drawText(client.textRenderer, layout.text, 0, 0, textColor, true);
        matrices.pop();
    }

    private static int multiplyAlpha(int argb, float mul) {
        int a = (argb >>> 24) & 0xFF;
        int na = Math.max(0, Math.min(255, Math.round(a * mul)));
        return (na << 24) | (argb & 0xFFFFFF);
    }

    /** Rounded rectangle approximation using horizontal fill strips. */
    private static void drawRoundedRect(DrawContext context, int x1, int y1, int x2, int y2, float radius, int color) {
        if (x2 <= x1 || y2 <= y1) {
            return;
        }
        int r = Math.round(radius);
        r = Math.max(0, Math.min(r, Math.min((x2 - x1) / 2, (y2 - y1) / 2)));
        if (r <= 1) {
            context.fill(x1, y1, x2, y2, color);
            return;
        }
        for (int i = 0; i < r; i++) {
            double dy = r - i - 0.5;
            int inset = (int) Math.round(r - Math.sqrt(Math.max(0.0, r * r - dy * dy)));
            inset = Math.max(0, Math.min(inset, (x2 - x1) / 2));
            int ix1 = x1 + inset;
            int ix2 = x2 - inset;
            if (ix2 > ix1) {
                context.fill(ix1, y1 + i, ix2, y1 + i + 1, color);
                context.fill(ix1, y2 - i - 1, ix2, y2 - i, color);
            }
        }
        context.fill(x1, y1 + r, x2, y2 - r, color);
    }

    /** Palette used by the HUD editor color cycling. */
    public static Rgba[] textPalette() {
        return new Rgba[] {
            Rgba.DEFAULT,
            new Rgba(0.14f, 0.83f, 0.93f, 1.0f),
            new Rgba(0.55f, 0.36f, 0.96f, 1.0f),
            new Rgba(0.34f, 0.90f, 0.55f, 1.0f),
            new Rgba(0.98f, 0.80f, 0.25f, 1.0f),
            new Rgba(0.98f, 0.40f, 0.40f, 1.0f),
            new Rgba(1.0f, 1.0f, 1.0f, 1.0f)
        };
    }

    public static Rgba[] backgroundPalette() {
        return new Rgba[] {
            Rgba.BACKGROUND_DEFAULT,
            new Rgba(0.06f, 0.07f, 0.10f, 0.75f),
            new Rgba(0.10f, 0.11f, 0.17f, 0.35f),
            new Rgba(0.33f, 0.16f, 0.55f, 0.60f),
            new Rgba(0.05f, 0.40f, 0.45f, 0.60f),
            new Rgba(0.0f, 0.0f, 0.0f, 0.80f)
        };
    }
}
