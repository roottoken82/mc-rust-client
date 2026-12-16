package dev.vesper.sync;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.Objects;

/** A togglable feature and its free-form settings payload. */
public final class FeatureState {
    public boolean enabled;
    public JsonElement settings;

    public FeatureState() {
        this(false, new JsonObject());
    }

    public FeatureState(boolean enabled, JsonElement settings) {
        this.enabled = enabled;
        this.settings = settings == null ? new JsonObject() : settings.deepCopy();
    }

    public FeatureState copy() {
        return new FeatureState(enabled, settings);
    }

    public void normalize() {
        if (settings == null) {
            settings = new JsonObject();
        } else {
            settings = settings.deepCopy();
        }
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof FeatureState other)) return false;
        return enabled == other.enabled && Objects.equals(settings, other.settings);
    }

    @Override
    public int hashCode() {
        return Objects.hash(enabled, settings);
    }
}
