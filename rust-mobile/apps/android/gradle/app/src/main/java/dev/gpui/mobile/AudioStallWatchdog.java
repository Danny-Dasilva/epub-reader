package dev.gpui.mobile;

import java.util.function.LongPredicate;

/** Bounds active output without treating paused time as a stalled route. */
final class AudioStallWatchdog {
    // Allow ample time for an output route to reconnect.
    static final long STALL_TIMEOUT_MS = 120_000;

    private boolean initialized;
    private long highWater, lastProgress, lastClock, lastRevision;

    /** Call with a monotonically advancing work count and elapsed real time. */
    boolean stalled(long progress, boolean paused, long revision, long now, LongPredicate currentUnpaused) {
        if (!initialized || paused || revision != lastRevision || now < lastClock) {
            initialized = true;
            highWater = progress;
            lastProgress = now;
        } else if (progress > highWater) {
            highWater = progress;
            lastProgress = now;
        } else if (now - lastProgress >= STALL_TIMEOUT_MS) {
            // Serialize the final decision against pause/resume, including a
            // transition that began after these sampled values were read.
            if (currentUnpaused.test(revision)) return true;
            highWater = progress;
            lastProgress = now;
        }
        lastClock = now;
        lastRevision = revision;
        return false;
    }
}
