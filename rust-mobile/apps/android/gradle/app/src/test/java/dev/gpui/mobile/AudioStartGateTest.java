package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/** Exercises cancellation at each publication boundary. */
public final class AudioStartGateTest {
    private static void require(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        AtomicInteger released = new AtomicInteger();
        require(AudioStartGate.initialized(() -> true, released::incrementAndGet), "initialized track rejected");
        require(released.get() == 0, "initialized track released before publication");
        require(!AudioStartGate.initialized(() -> false, released::incrementAndGet), "uninitialized track accepted");
        require(released.get() == 1, "uninitialized track leaked");
        try {
            AudioStartGate.initialized(() -> { throw new IllegalStateException("state read failed"); }, released::incrementAndGet);
            throw new AssertionError("state failure suppressed");
        } catch (IllegalStateException expected) {
            require(released.get() == 2, "state-read failure leaked an unpublished track");
        }

        AtomicBoolean cancelled = new AtomicBoolean(true);
        AtomicInteger published = new AtomicInteger(), started = new AtomicInteger(), discarded = new AtomicInteger();
        require(!AudioStartGate.start(cancelled::get, published::incrementAndGet,
            started::incrementAndGet, discarded::incrementAndGet), "pre-cancel accepted");
        require(published.get() == 0 && started.get() == 0 && discarded.get() == 1, "pre-cancel cleanup");

        cancelled.set(false); discarded.set(0);
        require(!AudioStartGate.start(cancelled::get,
            () -> { published.incrementAndGet(); cancelled.set(true); }, started::incrementAndGet,
            discarded::incrementAndGet), "publication cancellation accepted");
        require(started.get() == 0 && discarded.get() == 1, "published track not discarded");

        cancelled.set(false); discarded.set(0);
        require(!AudioStartGate.start(cancelled::get, published::incrementAndGet,
            () -> { started.incrementAndGet(); cancelled.set(true); }, discarded::incrementAndGet), "start cancellation accepted");
        require(started.get() == 1 && discarded.get() == 1, "started track not discarded");

        cancelled.set(false); discarded.set(0);
        require(AudioStartGate.start(cancelled::get, published::incrementAndGet,
            started::incrementAndGet, discarded::incrementAndGet), "normal start rejected");
        require(discarded.get() == 0, "successful track discarded");

        AtomicInteger cleanup = new AtomicInteger();
        require(AudioStartGate.acquireFocus(() -> true, cleanup::incrementAndGet), "granted focus rejected");
        require(cleanup.get() == 0, "granted focus discarded");
        require(!AudioStartGate.acquireFocus(() -> false, cleanup::incrementAndGet), "denied focus accepted");
        require(cleanup.get() == 1, "denied focus not discarded");
        try {
            AudioStartGate.acquireFocus(() -> { throw new IllegalStateException("focus failure"); }, cleanup::incrementAndGet);
            throw new AssertionError("focus exception suppressed");
        } catch (IllegalStateException expected) {
            require(cleanup.get() == 2, "exceptional focus request not discarded");
        }

        // Force a resume to reacquire the still-published focus request after
        // denial but before cleanup. Cleanup must detach that request and
        // abandon the newly acquired focus before the failed start returns.
        FocusLossGate gate = new FocusLossGate();
        gate.advance();
        AtomicBoolean requestPublished = new AtomicBoolean(true), focusHeld = new AtomicBoolean(false);
        CountDownLatch cleanupEntered = new CountDownLatch(1), finishCleanup = new CountDownLatch(1);
        AtomicReference<Boolean> startResult = new AtomicReference<>();
        Thread start = new Thread(() -> startResult.set(AudioStartGate.acquireFocus(() -> false, () -> {
            cleanupEntered.countDown();
            try { finishCleanup.await(); } catch (InterruptedException error) { Thread.currentThread().interrupt(); throw new AssertionError(error); }
            boolean detached = gate.stop(() -> requestPublished.getAndSet(false));
            if (detached) focusHeld.set(false);
        })));
        start.start();
        require(cleanupEntered.await(2, TimeUnit.SECONDS), "denial cleanup did not begin");
        require(gate.resume(() -> { if (!requestPublished.get()) return false; focusHeld.set(true); return true; }), "resume did not reacquire");
        finishCleanup.countDown();
        start.join(2000);
        require(!start.isAlive(), "denial cleanup stuck");
        require(Boolean.FALSE.equals(startResult.get()), "denied start succeeded");
        require(!requestPublished.get() && !focusHeld.get(), "reacquired focus leaked after denied start");
    }
}
