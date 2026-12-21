package dev.gpui.mobile;

import java.util.function.LongSupplier;
import java.util.function.Supplier;

/** Extends AudioTrack's unsigned 32-bit head without locking around platform I/O. */
final class PlaybackHeadTracker {
    private Object output;
    private long epoch;
    private long issued;
    private long accepted;
    private long previous;
    private long wraps;
    private long extended;

    synchronized void bind(Object output) {
        this.output = output;
        epoch++;
        issued = 0;
        accepted = 0;
        previous = 0;
        wraps = 0;
        extended = 0;
    }

    long sample(Object expected, Supplier<Object> current, LongSupplier read) {
        final long capturedEpoch;
        final long ticket;
        synchronized (this) {
            if (expected == null || output != expected || current.get() != expected) return 0;
            capturedEpoch = epoch;
            ticket = ++issued;
        }
        // AudioTrack may block or throw; no tracker or global audio lock is held.
        long head = read.getAsLong() & 0xffffffffL;
        synchronized (this) {
            if (epoch != capturedEpoch || output != expected || current.get() != expected) return 0;
            // An earlier platform call can finish after a later one. Preserve
            // the latest accepted head rather than corrupting wrap accounting.
            if (ticket <= accepted) return extended;
            accepted = ticket;
            if (head < previous && previous - head > 0x80000000L) wraps++;
            previous = head;
            extended = (wraps << 32) + head;
            return extended;
        }
    }
}
