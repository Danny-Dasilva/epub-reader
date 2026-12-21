package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;

public final class JobClockFenceTest {
    private static void check(boolean value) { if (!value) throw new AssertionError(); }
    public static void main(String[] args) throws Exception {
        JobClockFence fence = new JobClockFence();
        Object old = new Object(), replacement = new Object();
        AtomicReference<Object> current = new AtomicReference<>(old);
        fence.bind(1, old);
        check(fence.sample(1, current::get, () -> 12) == 12);
        check(fence.sample(2, current::get, () -> 13) == -1);
        check(fence.sample(0, current::get, () -> 13) == -1);

        CountDownLatch entered = new CountDownLatch(1), release = new CountDownLatch(1);
        AtomicLong result = new AtomicLong();
        Thread worker = new Thread(() -> result.set(fence.sample(1, current::get, () -> {
            entered.countDown();
            try { release.await(); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
            return 42;
        })));
        worker.start(); entered.await();
        // Rebinding must not block on the stalled platform sampler.
        current.set(replacement);
        fence.bind(2, replacement);
        release.countDown(); worker.join();
        check(result.get() == -1);
        check(fence.sample(1, current::get, () -> 45) == -1);
        check(fence.sample(2, current::get, () -> 46) == 46);

        // Even reusing the same job number must not validate a new track.
        current.set(old);
        check(fence.sample(2, current::get, () -> 50) == -1);
        fence.bind(2, old);
        check(fence.sample(2, current::get, () -> 51) == 51);
        current.set(null);
        check(fence.sample(2, current::get, () -> 52) == -1);
    }
}
