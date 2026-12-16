package dev.vesper.sync;

import com.google.gson.annotations.SerializedName;
import java.util.Objects;

/**
 * A complete theme: identity + semantic colors.
 *
 * <p>Mirrors {@code Theme} in {@code launcher/crates/core/src/theme.rs}.
 * Built-in themes carry {@code preset}; user-created themes have {@code null}.
 * The default is the Classic preset.</p>
 */
public final class Theme {
    /** Format tag for theme import/export JSON. */
    public static final String THEME_FORMAT = "vesper-theme";
    /** Bump on any breaking change to the theme schema (import/export + sync). */
    public static final int THEME_VERSION = 1;

    public String id;
    public String name;
    /** Preset id for built-ins, {@code null} for user-created themes. */
    @SerializedName("preset")
    public String preset;
    public ThemeColors colors;

    /**
     * Gson construction defaults: identity/colors come from Classic while a
     * missing {@code preset} stays {@code null}, matching the Rust field-level
     * {@code #[serde(default)]} on {@code Option<String>}. Use
     * {@link Presets#classic()} for the default built-in theme.
     */
    public Theme() {
        Theme d = Presets.classic();
        this.id = d.id;
        this.name = d.name;
        this.preset = null;
        this.colors = d.colors.copy();
    }

    public Theme(Theme other) {
        this.id = other.id;
        this.name = other.name;
        this.preset = other.preset;
        this.colors = other.colors == null ? null : other.colors.copy();
    }

    public Theme(String id, String name, String preset, ThemeColors colors) {
        this.id = id;
        this.name = name;
        this.preset = preset;
        this.colors = colors;
    }

    public boolean isBuiltin() {
        return preset != null;
    }

    public Theme copy() {
        return new Theme(this);
    }

    /** Repair missing/null fields; {@code preset == null} is a valid user theme. */
    public void normalize() {
        Theme d = Presets.classic();
        if (id == null) id = d.id;
        if (name == null) name = d.name;
        if (colors == null) {
            colors = new ThemeColors();
        } else {
            colors.normalize();
        }
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof Theme other)) return false;
        return Objects.equals(id, other.id)
                && Objects.equals(name, other.name)
                && Objects.equals(preset, other.preset)
                && Objects.equals(colors, other.colors);
    }

    @Override
    public int hashCode() {
        return Objects.hash(id, name, preset, colors);
    }
}
