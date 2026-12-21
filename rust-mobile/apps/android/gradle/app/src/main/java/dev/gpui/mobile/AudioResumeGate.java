package dev.gpui.mobile;

import java.util.function.BooleanSupplier;

/** Release newly requested focus if resume cannot safely start output. */
final class AudioResumeGate {
    static boolean resume(BooleanSupplier interrupted, BooleanSupplier request,
            Runnable play, Runnable abandon) {
        boolean acquired = false;
        boolean resumed = false;
        try {
            if (interrupted.getAsBoolean() || !request.getAsBoolean()) return false;
            acquired = true;
            if (interrupted.getAsBoolean()) return false;
            play.run();
            if (interrupted.getAsBoolean()) return false;
            resumed = true;
            return true;
        } catch (RuntimeException error) {
            return false;
        } finally {
            if (acquired && !resumed) {
                // Preserve the original failed result even if the platform's
                // best-effort focus abandonment also fails.
                try { abandon.run(); } catch (RuntimeException ignored) {}
            }
        }
    }

    private AudioResumeGate() {}
}
