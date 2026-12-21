package dev.gpui.mobile;

/** Reject a cached position read that crossed an AudioTrack replacement. */
final class MediaPositionFence {
    static long millis(Object before, Object after, int rate, long frame) {
        if (before == null || before != after || rate <= 0 || frame < 0) return 0;
        return (frame / rate) * 1000 + (frame % rate) * 1000 / rate;
    }
    private MediaPositionFence() {}
}
