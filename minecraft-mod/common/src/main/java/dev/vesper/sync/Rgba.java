package dev.vesper.sync;

import java.util.Objects;

/** Normalized color, each channel in {@code 0.0..=1.0}. */
public final class Rgba {
    public static final Rgba DEFAULT = new Rgba(0.94f, 0.96f, 0.98f, 1.0f);
    public static final Rgba BACKGROUND_DEFAULT = new Rgba(0.10f, 0.11f, 0.15f, 0.55f);

    public float r;
    public float g;
    public float b;
    public float a;

    public Rgba() {
        this(0.94f, 0.96f, 0.98f, 1.0f);
    }

    public Rgba(float r, float g, float b, float a) {
        this.r = r;
        this.g = g;
        this.b = b;
        this.a = a;
    }

    public static Rgba rgba(float r, float g, float b, float a) {
        return new Rgba(r, g, b, a);
    }

    public Rgba copy() {
        return new Rgba(r, g, b, a);
    }

    public Rgba clamped() {
        return new Rgba(clamp01(r), clamp01(g), clamp01(b), clamp01(a));
    }

    public int argb() {
        Rgba c = clamped();
        int ai = Math.round(c.a * 255.0f);
        int ri = Math.round(c.r * 255.0f);
        int gi = Math.round(c.g * 255.0f);
        int bi = Math.round(c.b * 255.0f);
        return (ai << 24) | (ri << 16) | (gi << 8) | bi;
    }

    private static float clamp01(float v) {
        if (Float.isNaN(v)) {
            return 0.0f;
        }
        return Math.max(0.0f, Math.min(1.0f, v));
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof Rgba other)) return false;
        return Float.compare(r, other.r) == 0
                && Float.compare(g, other.g) == 0
                && Float.compare(b, other.b) == 0
                && Float.compare(a, other.a) == 0;
    }

    @Override
    public int hashCode() {
        return Objects.hash(r, g, b, a);
    }

    @Override
    public String toString() {
        return "Rgba[" + r + ", " + g + ", " + b + ", " + a + "]";
    }
}
