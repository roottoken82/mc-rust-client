package dev.vesper.sync;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonParseException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.time.OffsetDateTime;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import java.util.function.Consumer;

/**
 * Load/save/merge helpers for the versioned Rust<->Java sync contract.
 *
 * <p>Mirrors {@code launcher/crates/core/src/sync.rs}. Atomic writes use a
 * temp file in the same directory followed by {@code Files.move(..., ATOMIC_MOVE)}.
 * Schema versions newer than {@link SyncPayload#SCHEMA_VERSION} are rejected;
 * older versions are migrated forward.</p>
 */
public final class SyncFile {
    private static final Gson GSON = new GsonBuilder()
            .setPrettyPrinting()
            .disableHtmlEscaping()
            .create();

    private SyncFile() {}

    /** Thrown when the on-disk payload uses a schema newer than this build. */
    public static final class UnsupportedSchemaException extends RuntimeException {
        private final int found;
        private final int supported;

        public UnsupportedSchemaException(int found, int supported) {
            super("Unsupported sync schema version " + found + " (supported: " + supported + ")");
            this.found = found;
            this.supported = supported;
        }

        public int found() {
            return found;
        }

        public int supported() {
            return supported;
        }
    }

    /** Thrown when the file is not valid JSON for the contract. */
    public static final class InvalidSyncFileException extends RuntimeException {
        public InvalidSyncFileException(String message, Throwable cause) {
            super(message, cause);
        }
    }

    public static Gson gson() {
        return GSON;
    }

    public static String toJson(SyncPayload payload) {
        return payload.toJson();
    }

    public static SyncPayload fromJson(String json) {
        SyncPayload payload;
        try {
            payload = GSON.fromJson(json, SyncPayload.class);
        } catch (JsonParseException e) {
            throw new InvalidSyncFileException("Invalid vesper-sync.json: " + e.getMessage(), e);
        }
        if (payload == null) {
            throw new InvalidSyncFileException("vesper-sync.json is empty", null);
        }
        return migrateAndNormalize(payload);
    }

    private static SyncPayload migrateAndNormalize(SyncPayload payload) {
        payload.normalize();
        if (payload.schemaVersion > SyncPayload.SCHEMA_VERSION) {
            throw new UnsupportedSchemaException(payload.schemaVersion, SyncPayload.SCHEMA_VERSION);
        }
        // Older schema versions migrate forward here. Version 0 was never
        // shipped; treat it as v1 and fill missing fields with defaults.
        while (payload.schemaVersion < SyncPayload.SCHEMA_VERSION) {
            int from = payload.schemaVersion;
            if (from < 1) {
                payload.schemaVersion = 1;
            } else {
                payload.schemaVersion = SyncPayload.SCHEMA_VERSION;
            }
        }
        // Re-run after migration so newly introduced sections get defaults.
        payload.normalize();
        return payload;
    }

    /**
     * Load a payload from disk. Returns empty if the file does not exist.
     *
     * @throws UnsupportedSchemaException if the file has a newer schema
     * @throws InvalidSyncFileException if the file is malformed JSON
     */
    public static Optional<SyncPayload> load(Path path) throws IOException {
        if (!Files.exists(path)) {
            return Optional.empty();
        }
        String text = Files.readString(path, StandardCharsets.UTF_8);
        return Optional.of(fromJson(text));
    }

    /** Atomically write a payload to disk (temp file in the same dir + rename). */
    public static void save(Path path, SyncPayload payload) throws IOException {
        Path abs = path.toAbsolutePath();
        Path dir = abs.getParent();
        if (dir != null) {
            Files.createDirectories(dir);
        }
        String fileName = abs.getFileName() == null ? SyncPayload.SYNC_FILE_NAME : abs.getFileName().toString();
        Path tmp = (dir == null ? Path.of(".") : dir).resolve(
                "." + fileName + ".tmp-" + ProcessHandle.current().pid()
        );
        byte[] bytes = (toJson(payload) + "\n").getBytes(StandardCharsets.UTF_8);
        try {
            Files.write(tmp, bytes);
            try {
                Files.move(tmp, abs, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, abs, StandardCopyOption.REPLACE_EXISTING);
            }
        } catch (IOException e) {
            try {
                Files.deleteIfExists(tmp);
            } catch (IOException ignored) {
                // Preserve the original failure.
            }
            throw e;
        }
    }

    /**
     * Merge {@code incoming} over {@code base}.
     *
     * <p>Map fields merge per key ({@code incoming} wins on key collisions,
     * {@code base} keeps keys absent from {@code incoming}). Scalar fields and
     * {@code written_by}/{@code updated_at} come from {@code incoming}.</p>
     */
    public static SyncPayload merge(SyncPayload base, SyncPayload incoming) {
        SyncPayload out = incoming == null ? new SyncPayload() : incoming.copy();
        if (base == null) {
            out.normalize();
            return out;
        }
        SyncPayload b = base.copy();
        out.hotkeys = mergeMap(b.hotkeys, out.hotkeys, KeyBinding::copy);
        out.hud = mergeMap(b.hud, out.hud, HudElement::copy);
        out.features = mergeMap(b.features, out.features, FeatureState::copy);
        out.normalize();
        return out;
    }

    private static <V> Map<String, V> mergeMap(
            Map<String, V> base,
            Map<String, V> incoming,
            java.util.function.Function<V, V> copier
    ) {
        TreeMap<String, V> out = new TreeMap<>();
        if (base != null) {
            for (Map.Entry<String, V> e : base.entrySet()) {
                if (e.getKey() != null && e.getValue() != null) {
                    out.put(e.getKey(), copier.apply(e.getValue()));
                }
            }
        }
        if (incoming != null) {
            for (Map.Entry<String, V> e : incoming.entrySet()) {
                if (e.getKey() != null && e.getValue() != null) {
                    out.put(e.getKey(), copier.apply(e.getValue()));
                }
            }
        }
        return out;
    }

    /**
     * Merge two payloads by timestamp: the payload with the newer
     * {@code updated_at} acts as {@code incoming}. Equal or unparseable
     * timestamps prefer {@code b} as incoming.
     */
    public static SyncPayload mergeByTimestamp(SyncPayload a, SyncPayload b) {
        if (a == null) return b == null ? new SyncPayload() : b.copy();
        if (b == null) return a.copy();
        OffsetDateTime ta = a.updatedAtInstant();
        OffsetDateTime tb = b.updatedAtInstant();
        if (ta != null && tb != null) {
            if (tb.isBefore(ta)) {
                return merge(b, a);
            }
            return merge(a, b);
        }
        return merge(a, b);
    }

    /**
     * Reconcile a local payload against the on-disk file.
     *
     * <p>If the file does not exist, returns the local payload unchanged.
     * Otherwise the newer payload (by {@code updated_at}) is merged over the
     * older one and returned; the caller decides whether to persist it.</p>
     */
    public static Optional<SyncPayload> reconcile(Path path, SyncPayload local) throws IOException {
        Optional<SyncPayload> disk = load(path);
        if (disk.isEmpty()) {
            return Optional.empty();
        }
        return Optional.of(mergeByTimestamp(local, disk.get()));
    }

    /**
     * Reconcile against disk and persist the result atomically when the disk
     * file exists. Returns the reconciled payload.
     */
    public static SyncPayload reconcileAndSave(Path path, SyncPayload local) throws IOException {
        Optional<SyncPayload> disk = load(path);
        if (disk.isEmpty()) {
            save(path, local);
            return local.copy();
        }
        SyncPayload merged = mergeByTimestamp(local, disk.get());
        save(path, merged);
        return merged;
    }

    /** Convenience: mutate a payload copy, bump timestamp/writer, and save it. */
    public static SyncPayload updateAndSave(
            Path path,
            SyncPayload base,
            Writer writer,
            Consumer<SyncPayload> mutation
    ) throws IOException {
        SyncPayload out = base == null ? new SyncPayload() : base.copy();
        if (mutation != null) {
            mutation.accept(out);
        }
        out.writtenBy = writer == null ? Writer.MOD : writer;
        out.updatedAt = SyncPayload.nowRfc3339();
        out.normalize();
        save(path, out);
        return out;
    }
}
