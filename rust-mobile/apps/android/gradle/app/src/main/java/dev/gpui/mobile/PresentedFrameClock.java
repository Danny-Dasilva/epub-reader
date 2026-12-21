package dev.gpui.mobile;

/** Monotonic, submitted-frame-bounded view of Android's output positions. */
final class PresentedFrameClock {
    private static final long WRAP = 1L << 32;
    private static final long HALF = WRAP >>> 1;
    private static final long MASK = WRAP - 1;
    // Writers are serialized by NarratorAudio; Media3 reads on the main thread
    // without taking that lock or calling AudioTrack.
    private volatile long last;
    private long drainedTail;
    private long drainRevision;
    private long drainStartedNanos;

    long lastConfirmed() { return last; }

    void reset() {
        last = 0;
        drainedTail = 0;
    }

    long observe(long candidate, long submitted) {
        // An impossible position is not evidence that every submitted frame
        // has played. Clamping it to the queue tail could jump highlighting
        // several seconds ahead. A concurrent write may also publish its
        // submitted count just after this sample; a later sample can advance.
        if (submitted < last || candidate < 0 || candidate > submitted) return last;
        last = Math.max(last, candidate);
        return last;
    }

    /** Recover a stalled timestamp only at the end of a fully drained queue. */
    long confirmDrainedTail(long boundary, long head, long submitted, long revision, long nowNanos) {
        if (boundary <= 0 || submitted != boundary || head != boundary) {
            drainedTail = 0;
            return last;
        }
        if (drainedTail != boundary || drainRevision != revision || nowNanos < drainStartedNanos) {
            drainedTail = boundary;
            drainRevision = revision;
            drainStartedNanos = nowNanos;
            return last;
        }
        // This head tracks mixer consumption. Leave time for queued output
        // before trusting a drain that the normal timestamp missed.
        return nowNanos - drainStartedNanos >= 120_000_000L ? observe(boundary, submitted) : last;
    }

    /** A future committed timestamp is not evidence of already presented sound. */
    static long candidate(long head, boolean hasTimestamp, long timestampFrames,
            long timestampNanos, long nowNanos) {
        if (!hasTimestamp || timestampNanos <= 0 || timestampNanos > nowNanos) return head;
        // AudioTrack specifies only the low 32 timestamp bits as valid. Align
        // them to the nearest playback-head epoch so a 49-hour wrap cannot
        // freeze the word clock while the head continues advancing.
        long frame = (head & ~MASK) | (timestampFrames & MASK);
        if (frame > head && frame - head > HALF) {
            if (frame < WRAP) return head; // An impossible negative epoch.
            frame -= WRAP;
        } else if (head > frame && head - frame > HALF) {
            if (frame > Long.MAX_VALUE - WRAP) return head;
            frame += WRAP;
        }
        return frame;
    }

    /** Source frames that may be replaced by the measured speaker delay. */
    static long speakerSilenceBudget(long head, long timestampFrames, long timestampNanos,
            long nowNanos, int rate, int speedPercent) {
        long age = nowNanos - timestampNanos;
        if (timestampNanos <= 0 || age < 0 || age > 50_000_000L || head <= 0 || rate <= 0
                || !PlaybackSpeedPolicy.valid(speedPercent)) return 0;
        long frame = candidate(head, true, timestampFrames, timestampNanos, nowNanos);
        if (frame <= 0 || frame >= head) return 0;
        long scaledRate = (long) rate * speedPercent;
        // Use a conservative estimate when the mixer observation follows the
        // timestamp. Keep several milliseconds for clock and scheduling jitter.
        long reserve = scaledRate * (age + 16_000_000L) / 100_000_000_000L;
        long maximum = scaledRate / 1000;
        return Math.max(0, Math.min(maximum, head - frame - reserve));
    }
}
