package dev.vesper.sync;

import com.google.gson.annotations.SerializedName;
import java.util.Objects;

/**
 * Semantic theme color tokens. All values are {@code #RRGGBB} (opaque).
 *
 * <p>Mirrors {@code ThemeColors} in {@code launcher/crates/core/src/theme.rs}.</p>
 */
public final class ThemeColors {
    public String background;
    public String sidebar;
    public String card;
    public String elevated;
    public String text;
    @SerializedName("text_secondary")
    public String textSecondary;
    public String border;
    @SerializedName("accent_start")
    public String accentStart;
    @SerializedName("accent_end")
    public String accentEnd;
    public String hover;
    public String focus;
    public String selection;
    public String success;
    public String warning;
    public String error;

    /** Defaults to the Classic palette, matching the Rust {@code Default}. */
    public ThemeColors() {
        this(Presets.classic().colors);
    }

    public ThemeColors(ThemeColors other) {
        this(
                other.background,
                other.sidebar,
                other.card,
                other.elevated,
                other.text,
                other.textSecondary,
                other.border,
                other.accentStart,
                other.accentEnd,
                other.hover,
                other.focus,
                other.selection,
                other.success,
                other.warning,
                other.error
        );
    }

    public ThemeColors(
            String background,
            String sidebar,
            String card,
            String elevated,
            String text,
            String textSecondary,
            String border,
            String accentStart,
            String accentEnd,
            String hover,
            String focus,
            String selection,
            String success,
            String warning,
            String error
    ) {
        this.background = background;
        this.sidebar = sidebar;
        this.card = card;
        this.elevated = elevated;
        this.text = text;
        this.textSecondary = textSecondary;
        this.border = border;
        this.accentStart = accentStart;
        this.accentEnd = accentEnd;
        this.hover = hover;
        this.focus = focus;
        this.selection = selection;
        this.success = success;
        this.warning = warning;
        this.error = error;
    }

    public ThemeColors copy() {
        return new ThemeColors(this);
    }

    /** Repair missing/null fields with the Classic defaults. */
    public void normalize() {
        ThemeColors d = Presets.classic().colors;
        if (background == null) background = d.background;
        if (sidebar == null) sidebar = d.sidebar;
        if (card == null) card = d.card;
        if (elevated == null) elevated = d.elevated;
        if (text == null) text = d.text;
        if (textSecondary == null) textSecondary = d.textSecondary;
        if (border == null) border = d.border;
        if (accentStart == null) accentStart = d.accentStart;
        if (accentEnd == null) accentEnd = d.accentEnd;
        if (hover == null) hover = d.hover;
        if (focus == null) focus = d.focus;
        if (selection == null) selection = d.selection;
        if (success == null) success = d.success;
        if (warning == null) warning = d.warning;
        if (error == null) error = d.error;
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof ThemeColors other)) return false;
        return Objects.equals(background, other.background)
                && Objects.equals(sidebar, other.sidebar)
                && Objects.equals(card, other.card)
                && Objects.equals(elevated, other.elevated)
                && Objects.equals(text, other.text)
                && Objects.equals(textSecondary, other.textSecondary)
                && Objects.equals(border, other.border)
                && Objects.equals(accentStart, other.accentStart)
                && Objects.equals(accentEnd, other.accentEnd)
                && Objects.equals(hover, other.hover)
                && Objects.equals(focus, other.focus)
                && Objects.equals(selection, other.selection)
                && Objects.equals(success, other.success)
                && Objects.equals(warning, other.warning)
                && Objects.equals(error, other.error);
    }

    @Override
    public int hashCode() {
        return Objects.hash(
                background,
                sidebar,
                card,
                elevated,
                text,
                textSecondary,
                border,
                accentStart,
                accentEnd,
                hover,
                focus,
                selection,
                success,
                warning,
                error
        );
    }
}
