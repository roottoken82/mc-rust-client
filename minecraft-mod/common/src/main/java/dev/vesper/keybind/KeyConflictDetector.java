package dev.vesper.keybind;

import dev.vesper.sync.KeyConflict;
import dev.vesper.sync.SyncPayload;
import java.util.List;
import java.util.Map;

/**
 * Keybinding conflict detection matching the launcher core: actions collide
 * when their non-modifier key and modifier list are identical. The
 * {@code key.keyboard.unknown} placeholder never conflicts.
 */
public final class KeyConflictDetector {
    private KeyConflictDetector() {}

    public static List<KeyConflict> findConflicts(Map<String, dev.vesper.sync.KeyBinding> bindings) {
        return SyncPayload.findKeyConflicts(bindings);
    }

    /** Detect conflicts using the domain keybinding type. */
    public static List<KeyConflict> findDomainConflicts(Map<String, KeyBinding> bindings) {
        Map<String, dev.vesper.sync.KeyBinding> converted = new java.util.TreeMap<>();
        if (bindings != null) {
            for (Map.Entry<String, KeyBinding> e : bindings.entrySet()) {
                if (e.getKey() != null && e.getValue() != null) {
                    converted.put(e.getKey(), e.getValue().toSync());
                }
            }
        }
        return SyncPayload.findKeyConflicts(converted);
    }
}
