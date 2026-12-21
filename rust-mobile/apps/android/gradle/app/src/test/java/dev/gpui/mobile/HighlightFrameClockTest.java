package dev.gpui.mobile;

public final class HighlightFrameClockTest {
    private static void equal(long expected, long actual) {
        if (expected != actual) throw new AssertionError("expected " + expected + ", got " + actual);
    }

    private static long sample(HighlightFrameClock clock, long frame, long head, long submitted,
            long timestampMs, long nowMs, int underruns, long revision) {
        return clock.sample(frame, head, submitted, timestampMs * 1_000_000, nowMs * 1_000_000,
            24_000, 200, underruns, revision);
    }

    public static void main(String[] args) {
        HighlightFrameClock clock = new HighlightFrameClock();
        // Two head observations establish real progress. At 2× a 10 ms old timestamp
        // predicts 480 elapsed source frames, enough to reach the short word at 100119.
        equal(99_848, sample(clock, 99_848, 103_560, 116_644, 100, 101, 0, 1));
        equal(100_328, sample(clock, 99_848, 104_644, 116_644, 100, 110, 0, 1));
        equal(100_407, sample(clock, 99_850, 104_644, 116_644, 111, 113, 0, 1));

        // A stopped head, stale timestamp, depleted queue and underrun each disable projection.
        equal(99_850, sample(clock, 99_850, 104_644, 116_644, 140, 141, 0, 1));
        equal(101_000, sample(clock, 101_000, 105_000, 116_644, 111, 142, 0, 1));
        equal(102_000, sample(clock, 102_000, 106_000, 106_500, 141, 143, 0, 1));
        equal(103_000, sample(clock, 103_000, 107_000, 116_644, 142, 144, 1, 1));
        equal(104_096, sample(clock, 104_000, 108_000, 116_644, 143, 145, 1, 1));
        equal(104_000, sample(clock, 104_000, 109_000, 116_644, 143, 146, 1, 2));
        clock.reset();
        equal(1_000, sample(clock, 1_000, 3_000, 20_000, 148, 150, 0, 2));

        // At fast playback the confirmed timestamp can advance while Android's
        // head stays unchanged for more than one refresh interval.
        clock.reset();
        equal(210_937, sample(clock, 210_937, 216_371, 226_031, 197, 200, 0, 3));
        equal(212_507, sample(clock, 212_027, 216_371, 228_371, 222, 232, 0, 3));
        equal(212_891, sample(clock, 212_027, 216_371, 228_371, 222, 240, 0, 3));
        equal(212_027, sample(clock, 212_027, 216_371, 228_371, 262, 263, 0, 3));

        // A rejected or stale timestamp can hold the previous visual frame
        // while output progresses. It cannot project a new frame.
        clock.reset();
        equal(99_848, sample(clock, 99_848, 103_560, 116_644, 100, 101, 0, 4));
        equal(100_328, sample(clock, 99_848, 104_644, 116_644, 100, 110, 0, 4));
        equal(100_328, sample(clock, 99_848, 104_644, 116_644, 0, 117, 0, 4));
        equal(100_328, sample(clock, 99_848, 104_700, 116_644, 80, 121, 0, 4));
        equal(99_848, sample(clock, 99_848, 104_700, 116_644, 0, 152, 0, 4));

        AudioPlaybackControl controls = new AudioPlaybackControl();
        long before = controls.revision();
        equal(120, controls.runningClockSample(before, 100, () -> 120));
        controls.pause(() -> {
            equal(100, controls.runningClockSample(before, 100, () -> 120));
            equal(100, controls.runningClockSample(controls.revision(), 100, () -> 120));
        });
        controls.resume(() -> true);
        controls.changeRate(() -> {
            equal(100, controls.runningClockSample(controls.revision(), 100, () -> 120));
            equal(0, controls.runningClockSample(controls.revision(), 0, () -> {
                throw new AssertionError("Speaker estimate used during an in-flight rate change");
            }));
            return true;
        });
        equal(120, controls.runningClockSample(controls.revision(), 100, () -> 120));
    }
}
