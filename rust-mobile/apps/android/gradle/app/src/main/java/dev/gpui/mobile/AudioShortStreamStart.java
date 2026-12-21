package dev.gpui.mobile;

import java.util.function.BooleanSupplier;
import java.util.function.IntConsumer;
import java.util.function.IntSupplier;

/** Start an end-of-stream buffer that was too short to reach the threshold. */
final class AudioShortStreamStart {
    /**
     * Return true when no further attempt is needed. A false result means the
     * output is paused, interrupted, or no longer current; the caller may retry
     * after resume. Exceptions are left to the caller's normal output cleanup.
     */
    static boolean adjust(long submitted, long head, BooleanSupplier active,
            IntSupplier currentThreshold, IntConsumer setThreshold) {
        if (!active.getAsBoolean()) return false;
        // An impossible head cannot establish that the short track started.
        // Retry once a valid output position becomes available.
        if (submitted < 0 || head < 0 || head > submitted) return false;
        if (submitted <= 0 || submitted > Integer.MAX_VALUE || head != 0) return true;
        int threshold = currentThreshold.getAsInt();
        if (threshold <= 0 || submitted >= threshold) return true;
        // Pause or cancellation may have happened during the platform query.
        if (!active.getAsBoolean()) return false;
        setThreshold.accept((int) submitted);
        return true;
    }

    /** Experimental held-boundary tail, including a track resumed after pause. */
    static boolean adjustTail(long submitted, long head, BooleanSupplier active,
            IntSupplier currentThreshold, IntConsumer setThreshold) {
        if (!active.getAsBoolean()) return false;
        if (submitted < 0 || head < 0 || head > submitted) return false;
        long remaining = submitted - head;
        if (remaining == 0 || remaining > Integer.MAX_VALUE) return true;
        int threshold = currentThreshold.getAsInt();
        if (threshold <= 0 || remaining >= threshold) return true;
        if (!active.getAsBoolean()) return false;
        setThreshold.accept((int) remaining);
        return true;
    }

    private AudioShortStreamStart() {}
}
