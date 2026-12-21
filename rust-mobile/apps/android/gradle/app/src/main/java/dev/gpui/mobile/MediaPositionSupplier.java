package dev.gpui.mobile;

import java.util.function.LongSupplier;
import java.util.function.Supplier;

/** A single playback job's confirmed position; it never extrapolates time. */
final class MediaPositionSupplier {
    private final Object previousTrack;
    private final Supplier<Object> track;
    private final LongSupplier position;
    private long last;

    MediaPositionSupplier(Object previousTrack, Supplier<Object> track, LongSupplier position) {
        this.previousTrack = previousTrack;
        this.track = track;
        this.position = position;
    }

    synchronized long get() {
        Object before = track.get();
        // The previous job can still be tearing down when this job starts.
        if (before == null || before == previousTrack) return last;
        long candidate = position.getAsLong();
        if (before != track.get()) return last;
        if (candidate > last) last = candidate;
        return last;
    }
}
