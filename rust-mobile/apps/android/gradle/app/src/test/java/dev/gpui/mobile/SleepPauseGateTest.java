package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicBoolean;

/** Standalone race test: queued expiry and timer edits have one total order. */
public final class SleepPauseGateTest {
    private static void require(boolean value) { if (!value) throw new AssertionError(); }
    public static void main(String[] args) throws Exception {
        SleepPauseGate gate = new SleepPauseGate();
        gate.setRevision(1);
        gate.setRevision(2);
        AtomicBoolean paused = new AtomicBoolean();
        require(!gate.runIfCurrent(1, () -> paused.set(true)));
        require(!paused.get());
        require(gate.runIfCurrent(2, () -> paused.set(true)));
        require(paused.get());

        gate.setRevision(3);
        CountDownLatch entered = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        Thread oldPause = new Thread(() -> gate.runIfCurrent(3, () -> {
            entered.countDown();
            try { release.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
        }));
        oldPause.start();
        entered.await();
        AtomicBoolean changed = new AtomicBoolean();
        Thread edit = new Thread(() -> { gate.setRevision(4); changed.set(true); });
        edit.start();
        release.countDown();
        oldPause.join();
        edit.join();
        require(changed.get());
        require(!gate.runIfCurrent(3, () -> { throw new AssertionError("stale pause"); }));
        require(gate.runIfCurrent(4, () -> {}));
    }
}
