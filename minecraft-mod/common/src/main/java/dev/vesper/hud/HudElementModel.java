package dev.vesper.hud;

import dev.vesper.sync.Anchor;
import dev.vesper.sync.Background;
import dev.vesper.sync.HudElement;
import dev.vesper.sync.Rgba;
import java.util.Objects;

/**
 * Loader-neutral HUD element domain model: normalized position, scale,
 * visibility, anchor and styling, with clamping and small editing helpers used
 * by the HUD editor screen.
 */
public final class HudElementModel {
    public static final float MIN_SCALE = 0.25f;
    public static final float MAX_SCALE = 4.0f;
    public static final float MIN_WIDTH = 30.0f;

    private final String id;
    private final HudElement element;

    public HudElementModel(String id, HudElement element) {
        if (id == null || id.isBlank()) {
            throw new IllegalArgumentException("HUD element id must not be blank");
        }
        this.id = id;
        this.element = element == null ? new HudElement() : element.copy();
        this.element.normalize();
    }

    public static HudElementModel fromSync(String id, HudElement element) {
        return new HudElementModel(id, element);
    }

    public HudElement toSync() {
        HudElement out = element.copy();
        out.normalize();
        out.scale = clampScale(out.scale);
        out.background.normalize();
        return out;
    }

    public String id() {
        return id;
    }

    public boolean enabled() {
        return element.enabled;
    }

    public void setEnabled(boolean enabled) {
        element.enabled = enabled;
    }

    public float x() {
        return element.x;
    }

    public float y() {
        return element.y;
    }

    public void setPosition(float x, float y) {
        element.x = clamp01(x);
        element.y = clamp01(y);
    }

    /** Move normalized position by deltas, clamped to 0..1. */
    public void move(float dx, float dy) {
        setPosition(element.x + dx, element.y + dy);
    }

    public float scale() {
        return element.scale;
    }

    public void setScale(float scale) {
        element.scale = clampScale(scale);
    }

    public void adjustScale(float delta) {
        setScale(element.scale + delta);
    }

    public Anchor anchor() {
        return element.anchor;
    }

    public void setAnchor(Anchor anchor) {
        element.anchor = anchor == null ? Anchor.TOP_LEFT : anchor;
    }

    public void cycleAnchor() {
        element.anchor = element.anchor.next();
    }

    public Rgba color() {
        return element.color.copy();
    }

    public void setColor(Rgba color) {
        element.color = color == null ? Rgba.DEFAULT.copy() : color.clamped();
    }

    public Background background() {
        return element.background.copy();
    }

    public boolean backgroundEnabled() {
        return element.background.enabled;
    }

    public void setBackgroundEnabled(boolean enabled) {
        element.background.enabled = enabled;
    }

    public void toggleBackground() {
        element.background.enabled = !element.background.enabled;
    }

    public void setBackgroundColor(Rgba color) {
        element.background.color = color == null ? Rgba.BACKGROUND_DEFAULT.copy() : color.clamped();
    }

    public void setBackgroundRadius(float radius) {
        element.background.radius = Math.max(0.0f, radius);
    }

    public void setBackgroundBorder(boolean border) {
        element.background.border = border;
    }

    public HudElementModel copy() {
        return new HudElementModel(id, element);
    }

    private static float clamp01(float v) {
        if (Float.isNaN(v)) return 0.0f;
        return Math.max(0.0f, Math.min(1.0f, v));
    }

    private static float clampScale(float v) {
        if (Float.isNaN(v)) return 1.0f;
        return Math.max(MIN_SCALE, Math.min(MAX_SCALE, v));
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof HudElementModel other)) return false;
        return Objects.equals(id, other.id) && Objects.equals(element, other.element);
    }

    @Override
    public int hashCode() {
        return Objects.hash(id, element);
    }
}
