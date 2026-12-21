package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;

public final class AudioStartConcurrentTest {
    public static void main(String[] args) throws Exception {
        for (int stage = 0; stage < 2; stage++) {
            final int target = stage;
            AtomicBoolean cancelled = new AtomicBoolean();
            AtomicBoolean result = new AtomicBoolean(true);
            AtomicInteger discarded = new AtomicInteger();
            CountDownLatch entered = new CountDownLatch(1), resume = new CountDownLatch(1);
            Runnable waitAtBoundary = () -> {
                entered.countDown();
                try { if (!resume.await(5, TimeUnit.SECONDS)) throw new AssertionError("timeout"); }
                catch (InterruptedException e) { throw new AssertionError(e); }
            };
            Thread worker = new Thread(() -> result.set(AudioStartGate.start(cancelled::get,
                () -> { if (target == 0) waitAtBoundary.run(); },
                () -> { if (target == 1) waitAtBoundary.run(); }, discarded::incrementAndGet)));
            worker.start();
            if (!entered.await(5, TimeUnit.SECONDS)) throw new AssertionError("boundary timeout");
            cancelled.set(true);
            resume.countDown();
            worker.join(5000);
            if (worker.isAlive() || result.get() || discarded.get() != 1)
                throw new AssertionError("cancel did not discard exactly once at stage " + stage);
        }
    }
}
