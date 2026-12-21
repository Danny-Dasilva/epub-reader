package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicReference;

/** Regression for callbacks delivered after a new audio session starts. */
public final class FocusLossGateTest {
    public static void main(String[] args) throws Exception {
        FocusLossGate gate = new FocusLossGate();
        AtomicInteger pauses = new AtomicInteger();
        long old = gate.advance();
        FocusLossGate.Ticket stale = gate.capture(old);
        long replacement = gate.advance();
        if (gate.runIfCurrent(stale, pauses::incrementAndGet)) throw new AssertionError("stale callback accepted");
        if (!gate.runIfCurrent(gate.capture(replacement), pauses::incrementAndGet)) throw new AssertionError("current callback rejected");
        FocusLossGate.Ticket queuedBeforeResume = gate.capture(replacement);
        if (!gate.resume(() -> true)) throw new AssertionError("resume should succeed");
        if (gate.runIfCurrent(queuedBeforeResume, pauses::incrementAndGet)) throw new AssertionError("pre-resume loss paused resumed playback");
        FocusLossGate.Ticket newLoss = gate.capture(replacement);
        if (gate.resume(() -> false)) throw new AssertionError("resume should fail");
        if (!gate.runIfCurrent(newLoss, pauses::incrementAndGet)) throw new AssertionError("failed resume suppressed focus loss");
        FocusLossGate.Ticket afterResume = gate.capture(replacement);
        gate.advance(); // stop invalidates the current request too
        if (gate.runIfCurrent(afterResume, pauses::incrementAndGet)) throw new AssertionError("stopped callback accepted");
        if (pauses.get() != 2) throw new AssertionError("wrong pause count");

        // A callback that arrives during reacquisition captures the revision
        // only after the successful resume completes, so it remains actionable.
        FocusLossGate concurrent = new FocusLossGate();
        long generation = concurrent.advance();
        CountDownLatch entered = new CountDownLatch(1), release = new CountDownLatch(1);
        AtomicReference<FocusLossGate.Ticket> loss = new AtomicReference<>();
        Thread resume = new Thread(() -> concurrent.resume(() -> {
            entered.countDown();
            try { release.await(); } catch (InterruptedException error) { Thread.currentThread().interrupt(); return false; }
            return true;
        }));
        resume.start();
        entered.await();
        Thread callback = new Thread(() -> loss.set(concurrent.capture(generation)));
        callback.start();
        release.countDown();
        resume.join(); callback.join();
        if (!concurrent.runIfCurrent(loss.get(), () -> {})) throw new AssertionError("new focus loss was dropped");

        FocusLossGate teardown = new FocusLossGate();
        teardown.advance();
        AtomicReference<Object> resource = new AtomicReference<>(new Object());
        CountDownLatch detaching = new CountDownLatch(1), finishDetach = new CountDownLatch(1);
        CountDownLatch attempted = new CountDownLatch(1), checked = new CountDownLatch(1);
        AtomicReference<Boolean> resumeResult = new AtomicReference<>();
        Thread stop = new Thread(() -> teardown.stop(() -> {
            detaching.countDown();
            try { finishDetach.await(); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
            return resource.getAndSet(null);
        }));
        stop.start(); detaching.await();
        Thread racingResume = new Thread(() -> {
            attempted.countDown();
            resumeResult.set(teardown.resume(() -> { checked.countDown(); return resource.get() != null; }));
        });
        racingResume.start(); attempted.await();
        if (checked.await(100, java.util.concurrent.TimeUnit.MILLISECONDS))
            throw new AssertionError("resume ran during resource detachment");
        finishDetach.countDown(); stop.join(); racingResume.join();
        if (!Boolean.FALSE.equals(resumeResult.get())) throw new AssertionError("resume used detached focus");

    }
}
