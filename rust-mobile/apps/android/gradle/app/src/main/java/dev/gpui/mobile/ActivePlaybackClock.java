package dev.gpui.mobile;

/** Monotonic elapsed time in the applied playing state. Caller serializes access. */
final class ActivePlaybackClock {
    private long lastMillis;
    private long activeMillis;
    private boolean running;

    void reset(long now, boolean playing) {
        if (now < 0) throw new IllegalArgumentException("negative monotonic time");
        lastMillis = now;
        activeMillis = 0;
        running = playing;
    }

    /** Return the last confirmed value if the clock regresses. */
    long sample(long now) {
        if (now < lastMillis) return activeMillis;
        long delta = now - lastMillis;
        if (running) activeMillis = saturatedAdd(activeMillis, delta);
        lastMillis = now;
        return activeMillis;
    }

    /** Account time through the applied transition, then change state. */
    boolean transition(long now, boolean playing) {
        if (now < lastMillis) return false;
        sample(now);
        running = playing;
        return true;
    }

    private static long saturatedAdd(long a, long b) {
        return Long.MAX_VALUE - a < b ? Long.MAX_VALUE : a + b;
    }
}
