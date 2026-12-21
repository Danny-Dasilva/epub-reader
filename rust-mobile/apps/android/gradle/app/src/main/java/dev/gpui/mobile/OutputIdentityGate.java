package dev.gpui.mobile;

import java.util.function.BooleanSupplier;
import java.util.function.Supplier;

/** Serializes output publication with identity-checked detachment. */
final class OutputIdentityGate {
    synchronized void publish(Runnable publish) { publish.run(); }

    /** Apply a short bookkeeping update only to the output that owns it. */
    synchronized boolean updateIf(BooleanSupplier matches, Runnable update) {
        if (!matches.getAsBoolean()) return false;
        update.run();
        return true;
    }

    synchronized <T> T detachIf(BooleanSupplier matches, Supplier<T> detach) {
        return matches.getAsBoolean() ? detach.get() : null;
    }
}
