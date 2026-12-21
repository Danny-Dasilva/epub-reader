package dev.gpui.mobile;

import java.util.function.BooleanSupplier;
import java.util.function.IntConsumer;
import java.util.function.LongPredicate;
import java.util.function.LongSupplier;

/** Bounded nonblocking writes keep submitted-frame accounting current. */
final class PcmWriteLoop {
    interface Writer { int write(int offset, int count); }
    private static final int BACKOFF_MS = 5;

    static boolean write(int total, int maxChunk, Writer writer, BooleanSupplier paused,
            BooleanSupplier cancelled, IntConsumer accepted, LongSupplier controlRevision,
            LongPredicate currentUnpaused, LongSupplier elapsedMillis) {
        return write(total, maxChunk, writer, paused, cancelled, accepted, controlRevision,
            currentUnpaused, elapsedMillis, PcmWriteLoop::waitBriefly);
    }

    static boolean write(int total, int maxChunk, Writer writer, BooleanSupplier paused,
            BooleanSupplier cancelled, IntConsumer accepted, LongSupplier controlRevision,
            LongPredicate currentUnpaused, LongSupplier elapsedMillis, BooleanSupplier wait) {
        return write(total, maxChunk, writer, paused, cancelled, accepted, controlRevision,
            currentUnpaused, elapsedMillis, wait, wait);
    }

    static boolean writeWithPauseWait(int total, int maxChunk, Writer writer, BooleanSupplier paused,
            BooleanSupplier cancelled, IntConsumer accepted, LongSupplier controlRevision,
            LongPredicate currentUnpaused, LongSupplier elapsedMillis, BooleanSupplier pauseWait) {
        return write(total, maxChunk, writer, paused, cancelled, accepted, controlRevision,
            currentUnpaused, elapsedMillis, PcmWriteLoop::waitBriefly, pauseWait);
    }

    private static boolean write(int total, int maxChunk, Writer writer, BooleanSupplier paused,
            BooleanSupplier cancelled, IntConsumer accepted, LongSupplier controlRevision,
            LongPredicate currentUnpaused, LongSupplier elapsedMillis, BooleanSupplier wait,
            BooleanSupplier pauseWait) {
        if (total < 0 || maxChunk <= 0) return false;
        int offset = 0;
        AudioStallWatchdog watchdog = new AudioStallWatchdog();
        while (offset < total) {
            if (cancelled.getAsBoolean()) return false;
            if (paused.getAsBoolean()) {
                if (!pauseWait.getAsBoolean()) return false;
                continue;
            }
            int requested = Math.min(maxChunk, total - offset);
            int written = writer.write(offset, requested);
            if (written < 0 || written > requested) return false;
            if (written == 0) {
                // A full queue is normal; only fail when no frame has been
                // accepted for the entire active-output watchdog interval.
                long now = elapsedMillis.getAsLong();
                long revision = controlRevision.getAsLong();
                if (watchdog.stalled(offset, paused.getAsBoolean(), revision, now, currentUnpaused)) return false;
                if (!wait.getAsBoolean()) return false;
                continue;
            }
            offset += written;
            accepted.accept(written);
        }
        return !cancelled.getAsBoolean();
    }

    static boolean waitBriefly() {
        try { Thread.sleep(BACKOFF_MS); return true; }
        catch (InterruptedException error) { Thread.currentThread().interrupt(); return false; }
    }

    private PcmWriteLoop() {}
}
