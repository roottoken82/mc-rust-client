package dev.vesper.sync;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.annotations.SerializedName;
import java.time.OffsetDateTime;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeParseException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.TreeMap;

/**
 * The full exchange payload. Writers always emit a complete document.
 *
 * <p>Mirrors {@code SyncPayload} in {@code launcher/crates/core/src/sync.rs}.
 * Map fields use {@link TreeMap} to match the Rust {@code BTreeMap} ordering.</p>
 */
public final class SyncPayload {
    public static final int SCHEMA_VERSION = 1;
    public static final String SYNC_FILE_NAME = "vesper-sync.json";

    private static final Gson PRETTY_GSON = new GsonBuilder()
            .setPrettyPrinting()
            .disableHtmlEscaping()
            .create();

    @SerializedName("schema_version")
    public int schemaVersion;

    @SerializedName("written_by")
    public Writer writtenBy;

    /** RFC 3339 timestamp of the last write. */
    @SerializedName("updated_at")
    public String updatedAt;

    /** action id -> binding. */
    public Map<String, KeyBinding> hotkeys;

    /** hud element id -> element. */
    public Map<String, HudElement> hud;

    /** feature id -> state. */
    public Map<String, FeatureState> features;

    public GraphicsSettings graphics;
    public ThemeSettings theme;

    public SyncPayload() {
        this(new TreeMap<>(), new TreeMap<>(), new TreeMap<>());
    }

    private SyncPayload(
            Map<String, KeyBinding> hotkeys,
            Map<String, HudElement> hud,
            Map<String, FeatureState> features
    ) {
        this.schemaVersion = SCHEMA_VERSION;
        this.writtenBy = Writer.LAUNCHER;
        this.updatedAt = nowRfc3339();
        this.hotkeys = hotkeys;
        this.hud = hud;
        this.features = features;
        this.graphics = new GraphicsSettings();
        this.theme = new ThemeSettings();
    }

    /** A fresh payload with default theme/graphics, no hotkeys/hud/features. */
    public static SyncPayload newPayload(Writer writer) {
        SyncPayload p = new SyncPayload();
        p.schemaVersion = SCHEMA_VERSION;
        p.writtenBy = writer == null ? Writer.LAUNCHER : writer;
        p.updatedAt = nowRfc3339();
        return p;
    }

    public static String nowRfc3339() {
        return OffsetDateTime.now(ZoneOffset.UTC).format(DateTimeFormatter.ISO_OFFSET_DATE_TIME);
    }

    /** Parses {@code updated_at} as an instant, or returns null when invalid. */
    public OffsetDateTime updatedAtInstant() {
        if (updatedAt == null) {
            return null;
        }
        try {
            return OffsetDateTime.parse(updatedAt, DateTimeFormatter.ISO_OFFSET_DATE_TIME)
                    .withOffsetSameInstant(ZoneOffset.UTC);
        } catch (DateTimeParseException e) {
            return null;
        }
    }

    /** Deep copy, normalizing null fields to their contract defaults. */
    public SyncPayload copy() {
        SyncPayload out = new SyncPayload();
        out.schemaVersion = schemaVersion;
        out.writtenBy = writtenBy == null ? Writer.LAUNCHER : writtenBy;
        out.updatedAt = updatedAt == null ? nowRfc3339() : updatedAt;
        out.hotkeys = new TreeMap<>();
        if (hotkeys != null) {
            for (Map.Entry<String, KeyBinding> e : hotkeys.entrySet()) {
                if (e.getKey() != null && e.getValue() != null) {
                    out.hotkeys.put(e.getKey(), e.getValue().copy());
                }
            }
        }
        out.hud = new TreeMap<>();
        if (hud != null) {
            for (Map.Entry<String, HudElement> e : hud.entrySet()) {
                if (e.getKey() != null && e.getValue() != null) {
                    out.hud.put(e.getKey(), e.getValue().copy());
                }
            }
        }
        out.features = new TreeMap<>();
        if (features != null) {
            for (Map.Entry<String, FeatureState> e : features.entrySet()) {
                if (e.getKey() != null && e.getValue() != null) {
                    out.features.put(e.getKey(), e.getValue().copy());
                }
            }
        }
        out.graphics = graphics == null ? new GraphicsSettings() : graphics.copy();
        out.theme = theme == null ? new ThemeSettings() : theme.copy();
        out.normalize();
        return out;
    }

    /** Repair missing/null fields after deserialization. */
    public void normalize() {
        if (schemaVersion <= 0) {
            schemaVersion = SCHEMA_VERSION;
        }
        if (writtenBy == null) {
            writtenBy = Writer.LAUNCHER;
        }
        if (updatedAt == null || updatedAt.isBlank()) {
            updatedAt = nowRfc3339();
        }
        if (hotkeys == null) {
            hotkeys = new TreeMap<>();
        } else {
            TreeMap<String, KeyBinding> sorted = new TreeMap<>();
            for (Map.Entry<String, KeyBinding> e : hotkeys.entrySet()) {
                if (e.getKey() == null) continue;
                KeyBinding b = e.getValue() == null ? new KeyBinding() : e.getValue();
                b.normalize();
                sorted.put(e.getKey(), b);
            }
            hotkeys = sorted;
        }
        if (hud == null) {
            hud = new TreeMap<>();
        } else {
            TreeMap<String, HudElement> sorted = new TreeMap<>();
            for (Map.Entry<String, HudElement> e : hud.entrySet()) {
                if (e.getKey() == null) continue;
                HudElement h = e.getValue() == null ? new HudElement() : e.getValue();
                h.normalize();
                sorted.put(e.getKey(), h);
            }
            hud = sorted;
        }
        if (features == null) {
            features = new TreeMap<>();
        } else {
            TreeMap<String, FeatureState> sorted = new TreeMap<>();
            for (Map.Entry<String, FeatureState> e : features.entrySet()) {
                if (e.getKey() == null) continue;
                FeatureState f = e.getValue() == null ? new FeatureState() : e.getValue();
                f.normalize();
                sorted.put(e.getKey(), f);
            }
            features = sorted;
        }
        if (graphics == null) {
            graphics = new GraphicsSettings();
        }
        graphics.normalize();
        if (theme == null) {
            theme = new ThemeSettings();
        }
        theme.normalize();
    }

    public String toJson() {
        return PRETTY_GSON.toJson(normalizeForSerialization());
    }

    private SyncPayload normalizeForSerialization() {
        SyncPayload c = copy();
        // Always emit every map section as a JSON object rather than null.
        if (c.hotkeys == null) c.hotkeys = new TreeMap<>();
        if (c.hud == null) c.hud = new TreeMap<>();
        if (c.features == null) c.features = new TreeMap<>();
        return c;
    }

    /**
     * Collects action ids that share the same non-modifier key and modifiers.
     * Mirrors {@code find_key_conflicts} in the Rust core.
     */
    public static List<KeyConflict> findKeyConflicts(Map<String, KeyBinding> bindings) {
        Map<String, List<String>> byChord = new TreeMap<>();
        Map<String, KeyBinding> chordSample = new TreeMap<>();
        if (bindings == null) {
            return List.of();
        }
        for (Map.Entry<String, KeyBinding> entry : bindings.entrySet()) {
            KeyBinding b = entry.getValue();
            if (b == null || b.key == null || KeyBinding.UNKNOWN_KEY.equals(b.key)) {
                continue;
            }
            List<String> mods = b.modifiers == null ? List.of() : b.modifiers;
            String keyPart = String.join("\u0001", mods) + "\u0002" + b.key;
            byChord.computeIfAbsent(keyPart, k -> new ArrayList<>()).add(entry.getKey());
            chordSample.putIfAbsent(keyPart, b);
        }
        List<KeyConflict> out = new ArrayList<>();
        for (Map.Entry<String, List<String>> agg : byChord.entrySet()) {
            if (agg.getValue().size() > 1) {
                List<String> actions = new ArrayList<>(agg.getValue());
                actions.sort(String::compareTo);
                KeyBinding sample = chordSample.get(agg.getKey());
                List<String> mods = sample.modifiers == null ? List.of() : List.copyOf(sample.modifiers);
                out.add(new KeyConflict(sample.key, mods, actions));
            }
        }
        out.sort((a, b) -> {
            String fa = a.actions().isEmpty() ? "" : a.actions().get(0);
            String fb = b.actions().isEmpty() ? "" : b.actions().get(0);
            return fa.compareTo(fb);
        });
        return out;
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof SyncPayload other)) return false;
        return schemaVersion == other.schemaVersion
                && writtenBy == other.writtenBy
                && Objects.equals(updatedAt, other.updatedAt)
                && Objects.equals(hotkeys, other.hotkeys)
                && Objects.equals(hud, other.hud)
                && Objects.equals(features, other.features)
                && Objects.equals(graphics, other.graphics)
                && Objects.equals(theme, other.theme);
    }

    @Override
    public int hashCode() {
        return Objects.hash(
                schemaVersion, writtenBy, updatedAt, hotkeys, hud, features, graphics, theme
        );
    }
}
