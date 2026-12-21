package dev.gpui.mobile;

/** Small bounded policy for the isolated debug AudioTrack experiment. */
final class SpeedProbePolicy {
    static boolean allowed(float speed) {
        return speed == 0.5f || speed == 1.0f || speed == 1.5f || speed == 2.0f;
    }
    static int bufferBytes(int minimum, int rate) {
        if (minimum <= 0 || rate <= 0) throw new IllegalArgumentException("invalid audio format");
        long size = Math.max((long) minimum * 2 + 4, (long) rate * 2);
        if (size > Integer.MAX_VALUE) throw new IllegalArgumentException("audio buffer too large");
        return (int) size;
    }
    static boolean confirmed(float requested, float applied, float pitch, int fallback, int failMode) {
        return allowed(requested) && Float.isFinite(applied) && Float.isFinite(pitch)
            && Math.abs(applied - requested) <= 0.0001f && Math.abs(pitch - 1f) <= 0.0001f
            && fallback == failMode;
    }
    private SpeedProbePolicy() {}
}
