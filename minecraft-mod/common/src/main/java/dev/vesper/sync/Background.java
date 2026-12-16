package dev.vesper.sync;

import java.util.Objects;

/** HUD element background/box styling. */
public final class Background {
    public boolean enabled;
    public Rgba color;
    /** Corner radius in logical pixels. */
    public float radius;
    /** Draw a 1px border in the element color. */
    public boolean border;

    public Background() {
        this(false, Rgba.BACKGROUND_DEFAULT.copy(), 4.0f, false);
    }

    public Background(boolean enabled, Rgba color, float radius, boolean border) {
        this.enabled = enabled;
        this.color = color == null ? Rgba.BACKGROUND_DEFAULT.copy() : color.copy();
        this.radius = radius;
        this.border = border;
    }

    public Background copy() {
        return new Background(enabled, color, radius, border);
    }

    public void normalize() {
        if (color == null) {
            color = Rgba.BACKGROUND_DEFAULT.copy();
        }
        if (Float.isNaN(radius) || radius < 0.0f) {
            radius = 0.0f;
        }
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof Background other)) return false;
        return enabled == other.enabled
                && Float.compare(radius, other.radius) == 0
                && border == other.border
                && Objects.equals(color, other.color);
    }

    @Override
    public int hashCode() {
        return Objects.hash(enabled, color, radius, border);
    }
}
