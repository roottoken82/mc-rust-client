package dev.vesper.sync;

import java.util.Objects;

/**
 * A single HUD element: position, scale and styling. {@code x}/{@code y} are
 * normalized screen coordinates ({@code 0.0..=1.0}) relative to {@code anchor}.
 */
public final class HudElement {
    public boolean enabled;
    public float x;
    public float y;
    public float scale;
    public Anchor anchor;
    public Rgba color;
    public Background background;

    public HudElement() {
        this(true, 0.02f, 0.02f, 1.0f, Anchor.TOP_LEFT, Rgba.DEFAULT.copy(), new Background());
    }

    public HudElement(
            boolean enabled,
            float x,
            float y,
            float scale,
            Anchor anchor,
            Rgba color,
            Background background
    ) {
        this.enabled = enabled;
        this.x = x;
        this.y = y;
        this.scale = scale;
        this.anchor = anchor == null ? Anchor.TOP_LEFT : anchor;
        this.color = color == null ? Rgba.DEFAULT.copy() : color.copy();
        this.background = background == null ? new Background() : background.copy();
    }

    public HudElement copy() {
        return new HudElement(enabled, x, y, scale, anchor, color, background);
    }

    public void normalize() {
        if (anchor == null) {
            anchor = Anchor.TOP_LEFT;
        }
        if (color == null) {
            color = Rgba.DEFAULT.copy();
        }
        if (background == null) {
            background = new Background();
        }
        background.normalize();
        if (Float.isNaN(x)) x = 0.0f;
        if (Float.isNaN(y)) y = 0.0f;
        if (Float.isNaN(scale) || scale <= 0.0f) scale = 1.0f;
        x = Math.max(0.0f, Math.min(1.0f, x));
        y = Math.max(0.0f, Math.min(1.0f, y));
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof HudElement other)) return false;
        return enabled == other.enabled
                && Float.compare(x, other.x) == 0
                && Float.compare(y, other.y) == 0
                && Float.compare(scale, other.scale) == 0
                && anchor == other.anchor
                && Objects.equals(color, other.color)
                && Objects.equals(background, other.background);
    }

    @Override
    public int hashCode() {
        return Objects.hash(enabled, x, y, scale, anchor, color, background);
    }
}
