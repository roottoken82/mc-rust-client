package dev.vesper.mojmap;

import dev.vesper.sync.ThemeSettings;

/** Hex-string theme parsing for Mojang-mapped GuiGraphics ARGB colors. */
public final class MojmapTheme {
    private MojmapTheme() {}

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

    public static int surface(ThemeSettings theme, float alpha) {
        return parse(theme.surface, alpha, 0xFF191D2B);
    }

    public static int primary(ThemeSettings theme) {
        return parse(theme.primary, 0xFF8B5CF6);
    }

    public static int accent(ThemeSettings theme) {
        return parse(theme.accent, 0xFF22D3EE);
    }

    public static int text(ThemeSettings theme) {
        return parse(theme.text, 0xFFF1F5F9);
    }

    public static int textSecondary(ThemeSettings theme) {
        return parse(theme.textSecondary, 0xFF94A3B8);
    }
}
