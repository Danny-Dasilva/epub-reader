package dev.gpui.mobile;

/** Shared, platform-independent playback-rate bounds and stream buffer sizing. */
final class PlaybackSpeedPolicy {
    static boolean valid(int percent) {
        return percent == 50 || percent == 75 || percent == 100
            || percent == 125 || percent == 150 || percent == 200;
    }
    static int bufferBytes(int minimum, int sampleRate) {
        if (minimum <= 0 || sampleRate <= 0) throw new IllegalArgumentException("invalid audio buffer inputs");
        // Strictly greater than 2× minimum for the fastest offered speed.
        return Math.max(Math.multiplyExact(minimum, 3), Math.multiplyExact(sampleRate, 2));
    }
    private PlaybackSpeedPolicy() {}
}
