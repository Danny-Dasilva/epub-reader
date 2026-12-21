package dev.gpui.mobile;

import java.util.function.BooleanSupplier;
import java.util.function.LongPredicate;
import java.util.function.LongSupplier;

/** Drain submitted frames and always release output, including on read failure. */
final class AudioDrainGate {
    // Allow ample time for audio route changes. This bounds only a stalled,
    // unpaused output; regular progress and pause/resume reset the deadline.
    static final long STALL_TIMEOUT_MS = AudioStallWatchdog.STALL_TIMEOUT_MS;

    static boolean drain(BooleanSupplier cancelled, LongSupplier presented, LongSupplier submitted,
            BooleanSupplier paused, LongSupplier controlRevision, LongPredicate currentUnpaused,
            LongSupplier elapsedMillis,
            BooleanSupplier wait, Runnable cleanup) {
        return drain(cancelled, presented, submitted, paused, controlRevision, currentUnpaused,
            elapsedMillis, wait, wait, cleanup);
    }

    static boolean drainWithPauseWait(BooleanSupplier cancelled, LongSupplier presented, LongSupplier submitted,
            BooleanSupplier paused, LongSupplier controlRevision, LongPredicate currentUnpaused,
            LongSupplier elapsedMillis, BooleanSupplier wait, BooleanSupplier pauseWait, Runnable cleanup) {
        return drain(cancelled, presented, submitted, paused, controlRevision, currentUnpaused,
            elapsedMillis, wait, pauseWait, cleanup);
    }

    private static boolean drain(BooleanSupplier cancelled, LongSupplier presented, LongSupplier submitted,
            BooleanSupplier paused, LongSupplier controlRevision, LongPredicate currentUnpaused,
            LongSupplier elapsedMillis, BooleanSupplier wait, BooleanSupplier pauseWait, Runnable cleanup) {
        AudioStallWatchdog watchdog = new AudioStallWatchdog();
        long confirmed = 0;
        try {
            for (;;) {
                if (cancelled.getAsBoolean()) return false;
                long candidate = presented.getAsLong();
                long bound = submitted.getAsLong();
                // A platform head outside the submitted range is not proof
                // that the final audio played. In particular, clamping an
                // impossible future head to `bound` would truncate the tail.
                // Likewise, an inconsistent shrinking bound cannot establish
                // completion of the previously confirmed output.
                if (bound < confirmed) return false;
                boolean valid = candidate >= confirmed && candidate <= bound;
                if (valid) confirmed = candidate;
                long frame = confirmed;
                // The platform position read may block while the service
                // cancels or replaces this output. Do not report a completed
                // drain from a sample that returned after that cancellation.
                if (valid && frame == bound) return !cancelled.getAsBoolean();
                long now = elapsedMillis.getAsLong();
                long revision = controlRevision.getAsLong();
                boolean isPaused = paused.getAsBoolean();
                if (watchdog.stalled(frame, isPaused, revision, now, currentUnpaused)) return false;
                if (!(isPaused ? pauseWait : wait).getAsBoolean()) return false;
            }
        } catch (IllegalStateException error) {
            // An invalid AudioTrack position is not evidence of completion.
            return false;
        } finally {
            cleanup.run();
        }
    }

    private AudioDrainGate() {}
}
