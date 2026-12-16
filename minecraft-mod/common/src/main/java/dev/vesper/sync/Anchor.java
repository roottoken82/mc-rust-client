package dev.vesper.sync;

import com.google.gson.annotations.SerializedName;

/** Where a HUD element anchors its normalized position. */
public enum Anchor {
    @SerializedName("top_left")
    TOP_LEFT("top_left"),
    @SerializedName("top_right")
    TOP_RIGHT("top_right"),
    @SerializedName("bottom_left")
    BOTTOM_LEFT("bottom_left"),
    @SerializedName("bottom_right")
    BOTTOM_RIGHT("bottom_right"),
    @SerializedName("center")
    CENTER("center");

    private final String jsonName;

    Anchor(String jsonName) {
        this.jsonName = jsonName;
    }

    public String jsonName() {
        return jsonName;
    }

    public Anchor next() {
        Anchor[] values = values();
        return values[(ordinal() + 1) % values.length];
    }
}
