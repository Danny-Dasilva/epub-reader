package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicReference;

/** Exercises publication and the same identity-checked cleanup used by drain. */
public final class OutputIdentityGateTest {
    private static void require(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        OutputIdentityGate outputGate = new OutputIdentityGate();
        FocusLossGate focusGate = new FocusLossGate();
        Object oldTrack = new Object(), newTrack = new Object();
        Object oldFocus = new Object(), newFocus = new Object();
        AtomicReference<Object> track = new AtomicReference<>(oldTrack);
        AtomicReference<Object> focus = new AtomicReference<>(oldFocus);
        AtomicReference<Object> released = new AtomicReference<>();
        long generation = focusGate.advance();
        CountDownLatch drainPending = new CountDownLatch(1), continueDrain = new CountDownLatch(1);
        Thread drain = new Thread(() -> {
            drainPending.countDown();
            try { continueDrain.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
            Object detached = focusGate.stopIfPresent(() -> outputGate.detachIf(
                () -> track.get() == oldTrack, () -> {
                    track.set(null);
                    return focus.getAndSet(null);
                }));
            if (detached != null) released.set(detached);
        });
        drain.start();
        drainPending.await();
        outputGate.publish(() -> { track.set(newTrack); focus.set(newFocus); });
        continueDrain.countDown();
        drain.join();
        require(track.get() == newTrack, "old drain detached replacement track");
        require(focus.get() == newFocus && released.get() == null, "old drain abandoned replacement focus");
        require(focusGate.capture(generation) != null, "stale cleanup invalidated focus generation");

        Object detached = focusGate.stopIfPresent(() -> outputGate.detachIf(
            () -> track.get() == newTrack, () -> {
                track.set(null);
                return focus.getAndSet(null);
            }));
        require(detached == newFocus && track.get() == null, "current output was not detached");
        require(focusGate.capture(generation) == null, "current cleanup must invalidate focus generation");

        // Exercise the actual drain finally path when a clock read is in flight
        // as the replacement is published.
        track.set(oldTrack); focus.set(oldFocus);
        CountDownLatch sampling = new CountDownLatch(1), sampled = new CountDownLatch(1);
        AtomicReference<Throwable> failure = new AtomicReference<>();
        Thread blockedDrain = new Thread(() -> {
            try {
                boolean ok = AudioDrainGate.drain(() -> track.get() != oldTrack, () -> {
                    sampling.countDown();
                    try { sampled.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
                    return 0;
                }, () -> 10, () -> false, () -> 0, ignored -> true, () -> 0, () -> false, () -> {
                    Object stale = focusGate.stopIfPresent(() -> outputGate.detachIf(
                        () -> track.get() == oldTrack, () -> {
                            track.set(null);
                            return focus.getAndSet(null);
                        }));
                    if (stale != null) released.set(stale);
                });
                require(!ok, "blocked old drain unexpectedly completed");
            } catch (Throwable error) { failure.set(error); }
        });
        released.set(null);
        blockedDrain.start(); sampling.await();
        outputGate.publish(() -> { track.set(newTrack); focus.set(newFocus); });
        sampled.countDown(); blockedDrain.join();
        if (failure.get() != null) throw new AssertionError(failure.get());
        require(track.get() == newTrack && focus.get() == newFocus && released.get() == null,
            "drain finally released a replacement output or focus");
    }
}
