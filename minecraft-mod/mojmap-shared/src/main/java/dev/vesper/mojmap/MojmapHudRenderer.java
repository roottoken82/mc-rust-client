package dev.vesper.mojmap;

import com.mojang.blaze3d.vertex.PoseStack;
import dev.vesper.sync.HudElement;
import dev.vesper.sync.Ids;
import dev.vesper.sync.Rgba;
import dev.vesper.sync.Theme;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.Locale;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.player.LocalPlayer;

/**
 * HUD renderer for the Mojang-mapped Forge/NeoForge adapters. Real live data
 * for FPS, coords, ping, CPS, clock, memory, speed, direction and session
 * playtime; other configured ids show an honest "not implemented" marker.
 */
public final class MojmapHudRenderer {
    private static final DateTimeFormatter CLOCK = DateTimeFormatter.ofPattern("HH:mm:ss");

    private final MojmapClient client;

    public MojmapHudRenderer(MojmapClient client) {
        this.client = client;
    }

    public void render(GuiGraphics graphics) {
        Minecraft mc = Minecraft.getInstance();
        if (mc == null || mc.player == null || mc.level == null) {
            return;
        }
        if (!client.hudVisible()) {
            return;
        }
        Map<String, HudElement> hud = client.config().hud();
        for (Map.Entry<String, HudElement> entry : hud.entrySet()) {
            HudElement element = entry.getValue();
            if (element == null || !element.enabled) {
                continue;
            }
            drawElement(graphics, mc, entry.getKey(), element, 1.0f);
        }
    }

    public String contentFor(Minecraft mc, String id) {
        if (mc == null) {
            return "not implemented";
        }
        LocalPlayer player = mc.player;
        return switch (id) {
            case Ids.Hud.FPS -> mc.getFps() + " FPS";
            case Ids.Hud.COORDS -> player == null
                    ? "XYZ -"
                    : String.format(Locale.ROOT, "XYZ %.1f %.1f %.1f", player.getX(), player.getY(), player.getZ());
            case Ids.Hud.PING -> {
                int ping = 0;
                if (mc.getConnection() != null && player != null) {
                    PlayerInfo info = mc.getConnection().getPlayerInfo(player.getUUID());
                    ping = info != null ? info.getLatency() : 0;
                }
                yield "Ping " + ping + " ms";
            }
            case Ids.Hud.CPS -> "CPS " + MojmapClickStats.leftCps() + " | " + MojmapClickStats.rightCps();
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
                double vx = player.getDeltaMovement().x;
                double vz = player.getDeltaMovement().z;
                yield String.format(Locale.ROOT, "Speed %.1f b/s", Math.sqrt(vx * vx + vz * vz) * 20.0);
            }
            case Ids.Hud.DIRECTION -> player == null
                    ? "Dir -"
                    : "Dir " + player.getDirection().getName().toUpperCase(Locale.ROOT);
            case Ids.Hud.PLAYTIME -> "Playtime " + formatPlaytime(client.sessionSeconds());
            default -> id + ": not implemented";
        };
    }

    private static String formatPlaytime(long seconds) {
        long h = seconds / 3600;
        long m = (seconds % 3600) / 60;
        long s = seconds % 60;
        return String.format(Locale.ROOT, "%02d:%02d:%02d", h, m, s);
    }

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

    public Layout computeLayout(Minecraft mc, HudElement element, String text) {
        int screenW = mc.getWindow().getGuiScaledWidth();
        int screenH = mc.getWindow().getGuiScaledHeight();
        float scale = Math.max(0.1f, element.scale);
        float textW = mc.font.width(text) * scale;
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

    private void drawElement(
            GuiGraphics graphics,
            Minecraft mc,
            String id,
            HudElement element,
            float alphaMul
    ) {
        String text = contentFor(mc, id);
        Layout layout = computeLayout(mc, element, text);
        int x1 = Math.round(layout.boxX);
        int y1 = Math.round(layout.boxY);
        int x2 = Math.round(layout.boxX + layout.boxW);
        int y2 = Math.round(layout.boxY + layout.boxH);
        if (element.background != null && element.background.enabled) {
            int bg = multiplyAlpha(element.background.color.argb(), alphaMul);
            drawRoundedRect(graphics, x1, y1, x2, y2, element.background.radius, bg);
            if (element.background.border) {
                int border = multiplyAlpha(element.color.argb(), alphaMul);
                graphics.renderOutline(x1, y1, Math.max(1, x2 - x1), Math.max(1, y2 - y1), border);
            }
        }
        int color = multiplyAlpha(element.color.argb(), alphaMul);
        PoseStack pose = graphics.pose();
        pose.pushPose();
        pose.translate(layout.textX, layout.textY, 0.0f);
        pose.scale(layout.scale, layout.scale, 1.0f);
        graphics.drawString(mc.font, layout.text, 0, 0, color, true);
        pose.popPose();
    }

    public void drawPreview(GuiGraphics graphics, Minecraft mc, String id, HudElement element, boolean selected) {
        float alphaMul = element.enabled ? 1.0f : 0.4f;
        String text = contentFor(mc, id);
        Layout layout = computeLayout(mc, element, text);
        drawElement(graphics, mc, id, element, alphaMul);
        if (selected) {
            Theme theme = client.config().theme();
            graphics.renderOutline(
                    Math.round(layout.boxX) - 1,
                    Math.round(layout.boxY) - 1,
                    Math.round(layout.boxW) + 2,
                    Math.round(layout.boxH) + 2,
                    MojmapTheme.focus(theme)
            );
        }
    }

    private static int multiplyAlpha(int argb, float mul) {
        int a = (argb >>> 24) & 0xFF;
        int na = Math.max(0, Math.min(255, Math.round(a * mul)));
        return (na << 24) | (argb & 0xFFFFFF);
    }

    private static void drawRoundedRect(GuiGraphics graphics, int x1, int y1, int x2, int y2, float radius, int color) {
        if (x2 <= x1 || y2 <= y1) {
            return;
        }
        int r = Math.round(radius);
        r = Math.max(0, Math.min(r, Math.min((x2 - x1) / 2, (y2 - y1) / 2)));
        if (r <= 1) {
            graphics.fill(x1, y1, x2, y2, color);
            return;
        }
        for (int i = 0; i < r; i++) {
            double dy = r - i - 0.5;
            int inset = (int) Math.round(r - Math.sqrt(Math.max(0.0, r * r - dy * dy)));
            inset = Math.max(0, Math.min(inset, (x2 - x1) / 2));
            int ix1 = x1 + inset;
            int ix2 = x2 - inset;
            if (ix2 > ix1) {
                graphics.fill(ix1, y1 + i, ix2, y1 + i + 1, color);
                graphics.fill(ix1, y2 - i - 1, ix2, y2 - i, color);
            }
        }
        graphics.fill(x1, y1 + r, x2, y2 - r, color);
    }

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
