package dev.rosty.mojmap;

import com.mojang.blaze3d.vertex.PoseStack;
import dev.rosty.sync.FeatureState;
import dev.rosty.sync.HudElement;
import dev.rosty.sync.Ids;
import dev.rosty.sync.Rgba;
import dev.rosty.sync.Theme;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.ItemStack;

/**
 * HUD renderer for the Mojang-mapped Forge/NeoForge adapters. Real live data
 * for FPS, ping, coords, compass, clock, playtime, keystrokes, CPS, enabled
 * modules, potions, armor durability, item counter, inventory preview,
 * direction, speed, memory, server and crosshair.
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
            return "";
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
            case Ids.Hud.COMPASS -> player == null
                    ? "Compass -"
                    : compassText(player.getYRot());
            case Ids.Hud.KEYSTROKES -> String.format(
                    Locale.ROOT,
                    "Keys W:%s A:%s S:%s D:%s Space:%s Shift:%s Sprint:%s",
                    onOff(mc.options.keyUp.isDown()),
                    onOff(mc.options.keyLeft.isDown()),
                    onOff(mc.options.keyDown.isDown()),
                    onOff(mc.options.keyRight.isDown()),
                    onOff(mc.options.keyJump.isDown()),
                    onOff(mc.options.keyShift.isDown()),
                    onOff(mc.options.keySprint.isDown())
            );
            case Ids.Hud.MODULES -> modulesText();
            case Ids.Hud.POTIONS -> potionsText(player);
            case Ids.Hud.ARMOR -> armorText(player);
            case Ids.Hud.ITEM_COUNTER -> itemCounterText(player);
            case Ids.Hud.INVENTORY_PREVIEW -> "Inv";
            case Ids.Hud.DIRECTION -> player == null
                    ? "Dir -"
                    : "Dir " + player.getDirection().getName().toUpperCase(Locale.ROOT);
            case Ids.Hud.PLAYTIME -> "Playtime " + formatPlaytime(client.sessionSeconds());
            case Ids.Hud.SERVER -> serverText(mc);
            case Ids.Hud.CROSSHAIR -> "";
            default -> "";
        };
    }

    private static String formatPlaytime(long seconds) {
        long h = seconds / 3600;
        long m = (seconds % 3600) / 60;
        long s = seconds % 60;
        return String.format(Locale.ROOT, "%02d:%02d:%02d", h, m, s);
    }

    private static String compassText(float yaw) {
        int degrees = Math.floorMod(Math.round(yaw), 360);
        String[] directions = {"S", "SE", "E", "NE", "N", "NW", "W", "SW"};
        int index = Math.floorMod((degrees + 22) / 45, directions.length);
        return String.format(Locale.ROOT, "%s %d°", directions[index], degrees);
    }

    private static String onOff(boolean state) {
        return state ? "on" : "-";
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

    private String modulesText() {
        Map<String, FeatureState> features = client.config().features();
        List<String> order = new ArrayList<>(List.of(
                Ids.Feature.ZOOM,
                Ids.Feature.CPS,
                Ids.Feature.TOGGLE_SPRINT,
                Ids.Feature.FULLBRIGHT,
                Ids.Feature.CLEAR_GLASS
        ));
        for (String id : features.keySet()) {
            if (!order.contains(id)) {
                order.add(id);
            }
        }
        List<String> enabled = new ArrayList<>();
        for (String id : order) {
            FeatureState state = features.get(id);
            if (state != null && state.enabled) {
                enabled.add(featureName(id));
            }
        }
        return enabled.isEmpty() ? "Modules -" : "Modules " + String.join(", ", enabled);
    }

    private static String potionsText(LocalPlayer player) {
        if (player == null) {
            return "Potions -";
        }
        StringBuilder sb = new StringBuilder();
        for (MobEffectInstance effect : player.getActiveEffects()) {
            if (sb.length() > 0) {
                sb.append(", ");
            }
            String name = effect.getEffect().value().getDisplayName().getString();
            sb.append(name).append(' ').append(effect.getAmplifier() + 1);
        }
        return sb.length() == 0 ? "Potions -" : "Potions " + sb;
    }

    private static String armorText(LocalPlayer player) {
        if (player == null) {
            return "Armor -";
        }
        Inventory inventory = player.getInventory();
        int[] slotOrder = {3, 2, 1, 0};
        String[] labels = {"Helmet", "Chestplate", "Leggings", "Boots"};
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < slotOrder.length; i++) {
            ItemStack stack = inventory.armor.get(slotOrder[i]);
            if (stack.isEmpty()) {
                continue;
            }
            if (sb.length() > 0) {
                sb.append(", ");
            }
            int max = stack.getMaxDamage();
            int remaining = Math.max(0, max - stack.getDamageValue());
            sb.append(labels[i]).append(' ').append(remaining);
            if (max > 0) {
                sb.append('/').append(max);
            }
        }
        return sb.length() == 0 ? "Armor -" : "Armor " + sb;
    }

    private static String itemCounterText(LocalPlayer player) {
        if (player == null) {
            return "Item -";
        }
        ItemStack held = player.getMainHandItem();
        if (held.isEmpty()) {
            return "Item -";
        }
        Inventory inventory = player.getInventory();
        int total = countMatching(inventory.items, held)
                + countMatching(inventory.armor, held)
                + countMatching(inventory.offhand, held);
        return String.format(
                Locale.ROOT,
                "Item %s %d/%d",
                held.getDisplayName().getString(),
                held.getCount(),
                total
        );
    }

    private static int countMatching(Iterable<ItemStack> stacks, ItemStack target) {
        int total = 0;
        for (ItemStack stack : stacks) {
            if (!stack.isEmpty() && stack.is(target.getItem())) {
                total += stack.getCount();
            }
        }
        return total;
    }

    private static String serverText(Minecraft mc) {
        ServerData server = mc.getCurrentServer();
        if (server == null || server.ip == null || server.ip.isBlank()) {
            return "Server -";
        }
        int players = 0;
        ClientPacketListener connection = mc.getConnection();
        if (connection != null) {
            players = connection.getOnlinePlayers().size();
        }
        return String.format(Locale.ROOT, "Server %s %d", server.ip, players);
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
        if (Ids.Hud.CROSSHAIR.equals(id)) {
            Layout layout = computeLayout(mc, element, "");
            drawElementBackground(graphics, element, layout, alphaMul);
            drawCrosshair(graphics, mc, element, alphaMul);
            return;
        }
        String text = contentFor(mc, id);
        if (text.isEmpty()) {
            return;
        }
        Layout layout = computeLayout(mc, element, text);
        drawElementBackground(graphics, element, layout, alphaMul);
        int color = multiplyAlpha(element.color.argb(), alphaMul);
        PoseStack pose = graphics.pose();
        pose.pushPose();
        pose.translate(layout.textX, layout.textY, 0.0f);
        pose.scale(layout.scale, layout.scale, 1.0f);
        graphics.drawString(mc.font, layout.text, 0, 0, color, true);
        pose.popPose();
        if (Ids.Hud.INVENTORY_PREVIEW.equals(id)) {
            drawInventoryGrid(graphics, mc, element, layout, alphaMul);
        }
    }

    private void drawElementBackground(
            GuiGraphics graphics,
            HudElement element,
            Layout layout,
            float alphaMul
    ) {
        if (element.background == null || !element.background.enabled) {
            return;
        }
        int x1 = Math.round(layout.boxX);
        int y1 = Math.round(layout.boxY);
        int x2 = Math.round(layout.boxX + layout.boxW);
        int y2 = Math.round(layout.boxY + layout.boxH);
        int bg = multiplyAlpha(element.background.color.argb(), alphaMul);
        drawRoundedRect(graphics, x1, y1, x2, y2, element.background.radius, bg);
        if (element.background.border) {
            int border = multiplyAlpha(element.color.argb(), alphaMul);
            graphics.renderOutline(x1, y1, Math.max(1, x2 - x1), Math.max(1, y2 - y1), border);
        }
    }

    private void drawCrosshair(
            GuiGraphics graphics,
            Minecraft mc,
            HudElement element,
            float alphaMul
    ) {
        int screenW = mc.getWindow().getGuiScaledWidth();
        int screenH = mc.getWindow().getGuiScaledHeight();
        int cx = Math.round(element.x * screenW);
        int cy = Math.round(element.y * screenH);
        float scale = Math.max(0.1f, element.scale);
        int arm = Math.max(1, Math.round(4.0f * scale));
        int gap = Math.max(1, Math.round(2.0f * scale));
        int thickness = Math.max(1, Math.round(scale));
        int half = thickness / 2;
        int color = multiplyAlpha(element.color.argb(), alphaMul);
        graphics.fill(cx - gap - arm, cy - half, cx - gap, cy - half + thickness, color);
        graphics.fill(cx + gap, cy - half, cx + gap + arm, cy - half + thickness, color);
        graphics.fill(cx - half, cy - gap - arm, cx - half + thickness, cy - gap, color);
        graphics.fill(cx - half, cy + gap, cx - half + thickness, cy + gap + arm, color);
    }

    private void drawInventoryGrid(
            GuiGraphics graphics,
            Minecraft mc,
            HudElement element,
            Layout layout,
            float alphaMul
    ) {
        LocalPlayer player = mc.player;
        Inventory inventory = player == null ? null : player.getInventory();
        int slotSize = 18;
        int gridY = 11;
        int slotBg = multiplyAlpha(
                element.background != null && element.background.enabled
                        ? element.background.color.argb()
                        : 0x66000000,
                alphaMul
        );
        int slotBorder = multiplyAlpha(element.color.argb(), alphaMul * 0.45f);
        int activeBorder = multiplyAlpha(element.color.argb(), alphaMul);
        PoseStack pose = graphics.pose();
        pose.pushPose();
        pose.translate(layout.textX, layout.textY, 0.0f);
        pose.scale(layout.scale, layout.scale, 1.0f);
        for (int i = 0; i < 4; i++) {
            ItemStack stack = inventory == null ? ItemStack.EMPTY : inventory.armor.get(3 - i);
            drawInventorySlot(graphics, i * slotSize, gridY, slotSize, stack, slotBg, slotBorder, false, activeBorder);
        }
        int hotbarY = gridY + slotSize + 1;
        int selected = inventory == null ? 0 : inventory.selected;
        for (int i = 0; i < 9; i++) {
            ItemStack stack = inventory == null ? ItemStack.EMPTY : inventory.items.get(i);
            drawInventorySlot(
                    graphics,
                    i * slotSize,
                    hotbarY,
                    slotSize,
                    stack,
                    slotBg,
                    slotBorder,
                    i == selected,
                    activeBorder
            );
        }
        pose.popPose();
    }

    private static void drawInventorySlot(
            GuiGraphics graphics,
            int x,
            int y,
            int size,
            ItemStack stack,
            int background,
            int border,
            boolean active,
            int activeBorder
    ) {
        drawRoundedRect(graphics, x, y, x + size, y + size, 2.0f, background);
        graphics.renderOutline(x, y, size, size, active ? activeBorder : border);
        if (stack != null && !stack.isEmpty()) {
            graphics.renderItem(stack, x + 1, y + 1);
        }
    }

    public void drawPreview(GuiGraphics graphics, Minecraft mc, String id, HudElement element, boolean selected) {
        float alphaMul = element.enabled ? 1.0f : 0.4f;
        boolean crosshair = Ids.Hud.CROSSHAIR.equals(id);
        String text = crosshair ? "" : contentFor(mc, id);
        if (text.isEmpty() && !crosshair) {
            return;
        }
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
