package dev.gpui.mobile;

import java.util.function.BooleanSupplier;

/** Recheck cancellation around track publication and the platform start call. */
final class AudioStartGate {
    /** Release an allocated track if validation fails before publication. */
    static boolean initialized(BooleanSupplier check, Runnable release) {
        boolean ready = false;
        try {
            ready = check.getAsBoolean();
            return ready;
        } finally {
            if (!ready) release.run();
        }
    }

    /** A rejected or failed focus request must detach the unpublished output. */
    static boolean acquireFocus(BooleanSupplier request, Runnable discard) {
        boolean accepted = false;
        try {
            accepted = request.getAsBoolean();
            return accepted;
        } finally {
            if (!accepted) discard.run();
        }
    }

    static boolean start(BooleanSupplier cancelled, Runnable publish, Runnable start,
            Runnable discard) {
        if (cancelled.getAsBoolean()) { discard.run(); return false; }
        publish.run();
        if (cancelled.getAsBoolean()) { discard.run(); return false; }
        start.run();
        if (cancelled.getAsBoolean()) { discard.run(); return false; }
        return true;
    }

    private AudioStartGate() {}
}
