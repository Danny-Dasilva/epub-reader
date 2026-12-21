package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/** Host test for timestamp selection and monotonic frame accounting. */
public final class PresentedFrameClockTest {
    private static void equal(long actual, long expected) {
        if (actual != expected) throw new AssertionError(actual + " != " + expected);
    }

    public static void main(String[] args) throws Exception {
        PresentedFrameClock clock = new PresentedFrameClock();
        equal(PresentedFrameClock.candidate(10, false, 20, 100, 101), 10);
        equal(PresentedFrameClock.candidate(10, true, 20, 102, 101), 10);
        equal(PresentedFrameClock.candidate(10, true, 20, 100, 101), 20);
        equal(PresentedFrameClock.candidate(10, true, 20, 0, 101), 10);
        long wrap = 1L << 32;
        equal(PresentedFrameClock.candidate(wrap + 20, true, 15, 100, 101), wrap + 15);
        equal(PresentedFrameClock.candidate(wrap + 20, true, 0xfffffff0L, 100, 101), wrap - 16);
        equal(PresentedFrameClock.candidate(wrap - 10, true, 5, 100, 101), wrap + 5);
        equal(PresentedFrameClock.candidate(10, true, 0xfffffff0L, 100, 101), 10);
        equal(PresentedFrameClock.speakerSilenceBudget(20_000, 18_000, 100_000_000,
            104_000_000, 24_000, 100), 1_520);
        equal(PresentedFrameClock.speakerSilenceBudget(20_000, 16_000, 100_000_000,
            104_000_000, 24_000, 200), 3_040);
        equal(PresentedFrameClock.speakerSilenceBudget(20_000, 10_000, 100_000_000,
            104_000_000, 24_000, 100), 2_400);
        equal(PresentedFrameClock.speakerSilenceBudget(20_000, 18_000, 100_000_000,
            155_000_000, 24_000, 100), 0);
        equal(PresentedFrameClock.speakerSilenceBudget(20_000, 18_000, 104_000_000,
            100_000_000, 24_000, 100), 0);
        equal(PresentedFrameClock.speakerSilenceBudget(20_000, 20_001, 100_000_000,
            104_000_000, 24_000, 100), 0);
        equal(PresentedFrameClock.speakerSilenceBudget(wrap + 20, 0xfffff800L, 100_000_000,
            104_000_000, 24_000, 100), 1_588);
        equal(clock.observe(10, 100), 10);
        equal(clock.observe(0, 100), 10); // failed position read retains last confirmed frame
        equal(clock.observe(5, 100), 10); // timestamp/head transition regressed
        equal(clock.observe(200, 100), 10); // impossible sample must not jump to queue tail
        equal(clock.observe(60, 100), 60); // later valid samples still advance
        equal(clock.observe(80, 40), 60); // inconsistent submitted count cannot regress
        equal(clock.observe(100, 100), 100); // the actual tail remains selectable
        clock.reset();
        equal(clock.observe(5, 10), 5); // new playback epoch
        equal(clock.observe(-1, 10), 5);

        // A media-position read must not wait for the lock held around a
        // stalled platform sample. It returns the last confirmed frame.
        CountDownLatch held = new CountDownLatch(1), release = new CountDownLatch(1);
        Thread blockedSampler = new Thread(() -> {
            synchronized (clock) {
                held.countDown();
                try { release.await(); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
            }
        });
        blockedSampler.start(); held.await();
        CountDownLatch read = new CountDownLatch(1);
        Thread reader = new Thread(() -> { equal(clock.lastConfirmed(), 5); read.countDown(); });
        reader.start();
        boolean completed = read.await(1, TimeUnit.SECONDS);
        release.countDown(); blockedSampler.join(); reader.join();
        if (!completed) throw new AssertionError("cached position blocked behind a sampler");
        clock.reset();
        equal(clock.lastConfirmed(), 0);

        equal(clock.observe(80, 100), 80);
        equal(clock.confirmDrainedTail(100, 99, 100, 1, 1_000_000_000L), 80);
        equal(clock.confirmDrainedTail(100, 100, 110, 1, 1_500_000_000L), 80);
        equal(clock.confirmDrainedTail(100, 101, 100, 1, 1_600_000_000L), 80);
        equal(clock.confirmDrainedTail(100, 100, 100, 1, 2_000_000_000L), 80);
        equal(clock.confirmDrainedTail(100, 100, 100, 1, 2_119_000_000L), 80);
        equal(clock.confirmDrainedTail(100, 100, 100, 2, 2_120_000_000L), 80);
        equal(clock.confirmDrainedTail(100, 100, 100, 2, 2_240_000_000L), 100);
        equal(clock.observe(90, 120), 100);
        clock.reset();
        equal(clock.confirmDrainedTail(100, 100, 100, 2, 3_000_000_000L), 0);
    }
}
