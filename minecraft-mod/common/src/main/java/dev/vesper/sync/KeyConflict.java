package dev.vesper.sync;

import java.util.List;

/** A keybinding collision between two or more actions. */
public record KeyConflict(String key, List<String> modifiers, List<String> actions) {
    public KeyConflict {
        modifiers = List.copyOf(modifiers);
        actions = List.copyOf(actions);
    }
}
