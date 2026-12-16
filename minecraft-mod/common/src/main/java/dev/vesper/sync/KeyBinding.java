package dev.vesper.sync;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * A keybinding: a Minecraft key identifier plus optional modifiers.
 * The {@code key} is a stable id, e.g. {@code "key.keyboard.c"},
 * {@code "key.mouse.left"}.
 */
public final class KeyBinding {
    public static final String UNKNOWN_KEY = "key.keyboard.unknown";

    public String key;
    public List<String> modifiers;

    public KeyBinding() {
        this(UNKNOWN_KEY, List.of());
    }

    public KeyBinding(String key, List<String> modifiers) {
        this.key = key == null ? UNKNOWN_KEY : key;
        this.modifiers = modifiers == null ? new ArrayList<>() : new ArrayList<>(modifiers);
    }

    public KeyBinding copy() {
        return new KeyBinding(key, modifiers);
    }

    public void normalize() {
        if (key == null || key.isBlank()) {
            key = UNKNOWN_KEY;
        }
        if (modifiers == null) {
            modifiers = new ArrayList<>();
        } else {
            modifiers = new ArrayList<>(modifiers);
        }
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
        return modifiers.isEmpty() ? key : modifiers + "+" + key;
    }
}
