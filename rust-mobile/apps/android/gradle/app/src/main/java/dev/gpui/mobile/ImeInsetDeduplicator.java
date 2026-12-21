package dev.gpui.mobile;

/** UI-thread-only change detection; each activity sends its first sample. */
final class ImeInsetDeduplicator {
    private boolean initialized;
    private int previousBits;

    boolean changed(float value) {
        int bits = Float.floatToIntBits(value == 0f ? 0f : value);
        if (initialized && bits == previousBits) return false;
        initialized = true;
        previousBits = bits;
        return true;
    }
}
