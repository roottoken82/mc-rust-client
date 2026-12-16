package dev.vesper.sync;

import com.google.gson.annotations.SerializedName;
import java.util.Objects;

/**
 * Theme colors (hex strings, {@code #rrggbb}). Kept as strings so the Java
 * side can render them directly without parsing.
 */
public final class ThemeSettings {
    public String background;
    public String surface;
    public String primary;
    public String accent;
    public String text;
    @SerializedName("text_secondary")
    public String textSecondary;

    public ThemeSettings() {
        this("#10121B", "#191D2B", "#8B5CF6", "#22D3EE", "#F1F5F9", "#94A3B8");
    }

    public ThemeSettings(
            String background,
            String surface,
            String primary,
            String accent,
            String text,
            String textSecondary
    ) {
        this.background = background;
        this.surface = surface;
        this.primary = primary;
        this.accent = accent;
        this.text = text;
        this.textSecondary = textSecondary;
    }

    public ThemeSettings copy() {
        return new ThemeSettings(background, surface, primary, accent, text, textSecondary);
    }

    public void normalize() {
        ThemeSettings d = new ThemeSettings();
        if (background == null) background = d.background;
        if (surface == null) surface = d.surface;
        if (primary == null) primary = d.primary;
        if (accent == null) accent = d.accent;
        if (text == null) text = d.text;
        if (textSecondary == null) textSecondary = d.textSecondary;
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof ThemeSettings other)) return false;
        return Objects.equals(background, other.background)
                && Objects.equals(surface, other.surface)
                && Objects.equals(primary, other.primary)
                && Objects.equals(accent, other.accent)
                && Objects.equals(text, other.text)
                && Objects.equals(textSecondary, other.textSecondary);
    }

    @Override
    public int hashCode() {
        return Objects.hash(background, surface, primary, accent, text, textSecondary);
    }
}
