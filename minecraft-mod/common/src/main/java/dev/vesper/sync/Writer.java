package dev.vesper.sync;

import com.google.gson.annotations.SerializedName;

/** Who last wrote the sync file. Drives merge direction. */
public enum Writer {
    @SerializedName("launcher")
    LAUNCHER("launcher"),
    @SerializedName("mod")
    MOD("mod");

    private final String jsonName;

    Writer(String jsonName) {
        this.jsonName = jsonName;
    }

    public String jsonName() {
        return jsonName;
    }
}
