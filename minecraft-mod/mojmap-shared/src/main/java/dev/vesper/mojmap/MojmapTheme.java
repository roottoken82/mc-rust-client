package dev.vesper.mojmap;

import dev.vesper.sync.Presets;
import dev.vesper.sync.Theme;
import dev.vesper.sync.ThemeColors;

/**
 * Hex-string theme parsing for Mojang-mapped GuiGraphics ARGB colors. Every UI
 * color is derived from the active {@link Theme}'s semantic tokens.
 */
public final class MojmapTheme {
    private MojmapTheme() {}

    private static ThemeColors colors(Theme theme) {
        if (theme != null && theme.colors != null) {
            return theme.colors;
        }
        return Presets.classic().colors;
    }

    public static int parse(String hex, int fallback) {
        return parse(hex, 1.0f, fallback);
    }

    public static int parse(String hex, float alpha, int fallback) {
        if (hex == null) {
            return fallback;
        }
        String s = hex.trim();
        if (s.startsWith("#")) {
            s = s.substring(1);
        }
        if (s.length() != 6) {
            return fallback;
        }
        try {
            int rgb = Integer.parseInt(s, 16);
            int a = Math.max(0, Math.min(255, Math.round(alpha * 255.0f)));
            return (a << 24) | (rgb & 0xFFFFFF);
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    public static int background(Theme theme, float alpha) {
        return parse(colors(theme).background, alpha, 0xFF000000);
    }

    public static int sidebar(Theme theme, float alpha) {
        return parse(colors(theme).sidebar, alpha, 0xFF0B0B0D);
    }

    public static int card(Theme theme, float alpha) {
        return parse(colors(theme).card, alpha, 0xFF141416);
    }

    public static int elevated(Theme theme, float alpha) {
        return parse(colors(theme).elevated, alpha, 0xFF1E1E22);
    }

    public static int text(Theme theme) {
        return parse(colors(theme).text, 0xFFFFFFFF);
    }

    public static int textSecondary(Theme theme) {
        return parse(colors(theme).textSecondary, 0xFFA1A1AA);
    }

    public static int border(Theme theme) {
        return parse(colors(theme).border, 0xFF29292E);
    }

    public static int accentStart(Theme theme) {
        return parse(colors(theme).accentStart, 0xFFF01425);
    }

    public static int accentEnd(Theme theme) {
        return parse(colors(theme).accentEnd, 0xFFFF7A18);
    }

    public static int hover(Theme theme) {
        return parse(colors(theme).hover, 0xFF232327);
    }

    public static int focus(Theme theme) {
        return parse(colors(theme).focus, 0xFFF01425);
    }

    public static int selection(Theme theme) {
        return parse(colors(theme).selection, 0xFFF01425);
    }

    public static int success(Theme theme) {
        return parse(colors(theme).success, 0xFF22C55E);
    }

    public static int warning(Theme theme) {
        return parse(colors(theme).warning, 0xFFF59E0B);
    }

    public static int error(Theme theme) {
        return parse(colors(theme).error, 0xFFEF4444);
    }

    /** RGB value (no alpha) for Minecraft text components. */
    public static int rgb(int argb) {
        return argb & 0xFFFFFF;
    }

    /** Blend two ARGB colors for the accent gradient. */
    public static int blend(int startArgb, int endArgb, float t) {
        float clamped = Math.max(0.0f, Math.min(1.0f, t));
        int a = lerp((startArgb >>> 24) & 0xFF, (endArgb >>> 24) & 0xFF, clamped);
        int r = lerp((startArgb >>> 16) & 0xFF, (endArgb >>> 16) & 0xFF, clamped);
        int g = lerp((startArgb >>> 8) & 0xFF, (endArgb >>> 8) & 0xFF, clamped);
        int b = lerp(startArgb & 0xFF, endArgb & 0xFF, clamped);
        return (a << 24) | (r << 16) | (g << 8) | b;
    }

    private static int lerp(int a, int b, float t) {
        return Math.max(0, Math.min(255, Math.round(a + (b - a) * t)));
    }
}
