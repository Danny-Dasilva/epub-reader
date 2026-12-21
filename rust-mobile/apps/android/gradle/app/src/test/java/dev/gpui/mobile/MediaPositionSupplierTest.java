package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;

public final class MediaPositionSupplierTest {
    public static void main(String[] args) {
        Object oldTrack = new Object(), newTrack = new Object(), laterTrack = new Object();
        AtomicReference<Object> track = new AtomicReference<>(oldTrack);
        AtomicLong frameMs = new AtomicLong(12000);
        MediaPositionSupplier position = new MediaPositionSupplier(oldTrack, track::get, frameMs::get);
        check(position.get() == 0, "old track leaked into new job");
        track.set(null);
        check(position.get() == 0, "loading advanced position");
        track.set(newTrack);
        frameMs.set(1000);
        check(position.get() == 1000, "new confirmed position missing");
        check(position.get() == 1000, "idle clock must not extrapolate");
        frameMs.set(900);
        check(position.get() == 1000, "backward or failed sample moved position");
        track.set(null);
        check(position.get() == 1000, "teardown reset confirmed position");
        track.set(newTrack);
        frameMs.set(1500);
        check(position.get() == 1500, "position did not advance");
        MediaPositionSupplier raced = new MediaPositionSupplier(null, track::get, () -> {
            track.set(laterTrack);
            return 5000;
        });
        check(raced.get() == 0, "raced track attributed an old position");
        MediaPositionSupplier nextJob = new MediaPositionSupplier(laterTrack, track::get, frameMs::get);
        check(nextJob.get() == 0, "new job inherited old job's position");
        System.out.println("Media position supplier passed");
    }
    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
