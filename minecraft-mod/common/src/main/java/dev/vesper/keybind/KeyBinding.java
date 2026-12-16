package dev.vesper.keybind;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * Loader-neutral keybinding domain type: a stable Minecraft key id plus
 * optional modifiers. Mirrors {@code dev.vesper.sync.KeyBinding} but offers
 * matching helpers for adapters.
 */
public final class KeyBinding {
    public static final String MOD_CTRL = "ctrl";
    public static final String MOD_SHIFT = "shift";
    public static final String MOD_ALT = "alt";
    public static final String UNKNOWN_KEY = "key.keyboard.unknown";

    private String key;
    private final List<String> modifiers;

    public KeyBinding(String key, List<String> modifiers) {
        this.key = key == null || key.isBlank() ? UNKNOWN_KEY : key;
        this.modifiers = modifiers == null ? new ArrayList<>() : new ArrayList<>(modifiers);
    }

    public static KeyBinding defaultBinding(String key) {
        return new KeyBinding(key, List.of());
    }

    public static KeyBinding fromSync(dev.vesper.sync.KeyBinding sync) {
        if (sync == null) {
            return new KeyBinding(UNKNOWN_KEY, List.of());
        }
        return new KeyBinding(sync.key, sync.modifiers);
    }

    public dev.vesper.sync.KeyBinding toSync() {
        return new dev.vesper.sync.KeyBinding(key, modifiers);
    }

    public String key() {
        return key;
    }

    public void setKey(String key) {
        this.key = key == null || key.isBlank() ? UNKNOWN_KEY : key;
    }

    public List<String> modifiers() {
        return List.copyOf(modifiers);
    }

    public boolean isUnknown() {
        return UNKNOWN_KEY.equals(key);
    }

    public KeyBinding withModifier(String modifier) {
        List<String> next = new ArrayList<>(modifiers);
        if (modifier != null && !modifier.isBlank() && !next.contains(modifier)) {
            next.add(modifier);
        }
        return new KeyBinding(key, next);
    }

    public KeyBinding copy() {
        return new KeyBinding(key, modifiers);
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof KeyBinding other)) return false;
        return Objects.equals(key, other.key) && Objects.equals(modifiers, other.modifiers);
    }

    @Override
    public int hashCode() {
        return Objects.hash(key, modifiers);
    }

    @Override
    public String toString() {
        return modifiers.isEmpty() ? key : String.join("+", modifiers) + "+" + key;
    }
}
