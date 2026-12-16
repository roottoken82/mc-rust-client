package dev.vesper.sync;

import com.google.gson.annotations.SerializedName;
import java.util.Objects;

/** Graphics settings applied by the mod / pushed by the launcher. */
public final class GraphicsSettings {
    @SerializedName("fps_limit")
    public int fpsLimit;

    public boolean vsync;

    /** {@code 0.5..=1.0} render-distance multiplier the mod clamps toward. */
    @SerializedName("render_distance_multiplier")
    public float renderDistanceMultiplier;

    public GraphicsSettings() {
        this(120, true, 1.0f);
    }

    public GraphicsSettings(int fpsLimit, boolean vsync, float renderDistanceMultiplier) {
        this.fpsLimit = fpsLimit;
        this.vsync = vsync;
        this.renderDistanceMultiplier = renderDistanceMultiplier;
    }

    public GraphicsSettings copy() {
        return new GraphicsSettings(fpsLimit, vsync, renderDistanceMultiplier);
    }

    public void normalize() {
        if (fpsLimit < 0) {
            fpsLimit = 0;
        }
        if (Float.isNaN(renderDistanceMultiplier)) {
            renderDistanceMultiplier = 1.0f;
        }
        renderDistanceMultiplier = Math.max(0.5f, Math.min(1.0f, renderDistanceMultiplier));
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof GraphicsSettings other)) return false;
        return fpsLimit == other.fpsLimit
                && vsync == other.vsync
                && Float.compare(renderDistanceMultiplier, other.renderDistanceMultiplier) == 0;
    }

    @Override
    public int hashCode() {
        return Objects.hash(fpsLimit, vsync, renderDistanceMultiplier);
    }
}
