package dev.gpui.mobile;

/** Estimates the frame for word paint between AudioTrack timestamp updates. */
final class HighlightFrameClock {
    private static final long MAX_AGE_NANOS = 30_000_000;
    private long revision = -1;
    private long lastHead;
    private long lastConfirmed;
    private long lastProgress;
    private long lastVisual;
    private long anchorTime;
    private long anchorFrame;
    private int lastUnderruns;

    void reset() { revision = -1; }

    long sample(long confirmed, long head, long submitted, long timestamp, long now,
            int sampleRate, int speed, int underruns, long currentRevision) {
        if (revision != currentRevision || head < lastHead || underruns != lastUnderruns) {
            revision = currentRevision;
            lastHead = head;
            lastConfirmed = confirmed;
            lastProgress = 0;
            lastVisual = confirmed;
            lastUnderruns = underruns;
            anchorTime = 0;
            return confirmed;
        }
        long maximumLead = sampleRate * (long) speed * MAX_AGE_NANOS / 100_000_000_000L;
        long age = now - timestamp;
        boolean freshTimestamp = timestamp > 0 && age >= 0 && age <= MAX_AGE_NANOS;
        // AudioTrack can refresh its timestamp before it updates the head. A
        // fresh advance of at least 1 ms of source audio also attests progress.
        if (head > lastHead || (freshTimestamp && confirmed - lastConfirmed >= Math.max(1, sampleRate / 1000))) {
            lastProgress = now;
        }
        lastHead = head;
        lastConfirmed = confirmed;
        // An empty or stalled track cannot attest to playback between timestamps.
        boolean qualified = underruns >= 0 && lastProgress != 0 && now - lastProgress <= MAX_AGE_NANOS
                && confirmed > 0 && head >= confirmed && submitted - head >= maximumLead;
        if (!freshTimestamp || !qualified) {
            // A rejected timestamp cannot advance the highlight. Retain a
            // previously qualified estimate while the same output is moving.
            lastVisual = qualified ? Math.min(head, Math.max(confirmed, lastVisual)) : confirmed;
            anchorTime = 0;
            return lastVisual;
        }
        if (anchorTime == 0 || timestamp < anchorTime || timestamp - anchorTime > 2 * MAX_AGE_NANOS) {
            anchorTime = timestamp;
            anchorFrame = confirmed;
        } else if (timestamp > anchorTime) {
            long prediction = anchorFrame + elapsedFrames(timestamp - anchorTime, sampleRate, speed);
            // Smooth timestamp jitter once per new platform timestamp. Repeated polls
            // in between continue at the selected rate without introducing a step.
            anchorFrame = prediction + (confirmed - prediction) / 8;
            anchorTime = timestamp;
        }
        long predicted = anchorFrame + elapsedFrames(age, sampleRate, speed);
        long lower = Math.max(1, confirmed - maximumLead);
        long upper = Math.min(head, confirmed + maximumLead);
        lastVisual = Math.min(upper, Math.max(lower, Math.max(lastVisual, predicted)));
        return lastVisual;
    }

    private static long elapsedFrames(long nanos, int rate, int speed) {
        return nanos * rate * speed / 100_000_000_000L;
    }
}
