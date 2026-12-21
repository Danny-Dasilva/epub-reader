package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;

/** Host checks for nonblocking reads, wrap extension and epoch fencing. */
public final class PlaybackHeadTrackerTest {
    private static void equal(long actual, long expected) {
        if (actual != expected) throw new AssertionError(actual + " != " + expected);
    }

    public static void main(String[] args) throws Exception {
        PlaybackHeadTracker tracker = new PlaybackHeadTracker();
        Object first = new Object(), second = new Object();
        AtomicReference<Object> current = new AtomicReference<>(first);
        tracker.bind(first);
        equal(tracker.sample(first, current::get, () -> 0xfffffff0L), 0xfffffff0L);
        equal(tracker.sample(first, current::get, () -> 5), (1L << 32) + 5);

        CountDownLatch started = new CountDownLatch(1), release = new CountDownLatch(1);
        AtomicLong late = new AtomicLong(-1);
        Thread slow = new Thread(() -> late.set(tracker.sample(first, current::get, () -> {
            started.countDown();
            try { release.await(); } catch (InterruptedException error) { throw new AssertionError(error); }
            return 6;
        })));
        slow.start();
        if (!started.await(1, TimeUnit.SECONDS)) throw new AssertionError("sample did not start");
        equal(tracker.sample(first, current::get, () -> 30), (1L << 32) + 30);
        release.countDown(); slow.join();
        equal(late.get(), (1L << 32) + 30);

        CountDownLatch oldStarted = new CountDownLatch(1), oldRelease = new CountDownLatch(1);
        AtomicLong oldResult = new AtomicLong(-1);
        Thread old = new Thread(() -> oldResult.set(tracker.sample(first, current::get, () -> {
            oldStarted.countDown();
            try { oldRelease.await(); } catch (InterruptedException error) { throw new AssertionError(error); }
            return 999;
        })));
        old.start();
        if (!oldStarted.await(1, TimeUnit.SECONDS)) throw new AssertionError("old sample did not start");
        // This bind must return without waiting for the blocked platform call.
        CountDownLatch rebound = new CountDownLatch(1);
        Thread replacement = new Thread(() -> { tracker.bind(second); current.set(second); rebound.countDown(); });
        replacement.start();
        boolean prompt = rebound.await(1, TimeUnit.SECONDS);
        oldRelease.countDown(); old.join(); replacement.join();
        if (!prompt) throw new AssertionError("replacement blocked behind platform read");
        equal(oldResult.get(), 0);
        equal(tracker.sample(second, current::get, () -> 7), 7);
        equal(tracker.sample(first, current::get, () -> 99), 0);

        CountDownLatch sameStarted = new CountDownLatch(1), sameRelease = new CountDownLatch(1);
        AtomicLong staleEpoch = new AtomicLong(-1);
        Thread stale = new Thread(() -> staleEpoch.set(tracker.sample(second, current::get, () -> {
            sameStarted.countDown();
            try { sameRelease.await(); } catch (InterruptedException error) { throw new AssertionError(error); }
            return 200;
        })));
        stale.start();
        if (!sameStarted.await(1, TimeUnit.SECONDS)) throw new AssertionError("same-output sample did not start");
        tracker.bind(second); // Even a reused object must not accept an old epoch.
        equal(tracker.sample(second, current::get, () -> 3), 3);
        sameRelease.countDown(); stale.join();
        equal(staleEpoch.get(), 0);
        equal(tracker.sample(second, current::get, () -> 4), 4);
    }
}
