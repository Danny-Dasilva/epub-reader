package dev.gpui.mobile;

import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.Set;

/** UI-thread-only tracking for overlapping IME inset animations. */
final class ImeAnimationGate {
    private final Set<Object> running = Collections.newSetFromMap(new IdentityHashMap<>());

    void prepare(Object animation, boolean affectsIme) {
        if (affectsIme) running.add(animation);
    }

    boolean active() { return !running.isEmpty(); }

    /** True only when the final tracked IME animation ends. */
    boolean end(Object animation) {
        return running.remove(animation) && running.isEmpty();
    }
}
