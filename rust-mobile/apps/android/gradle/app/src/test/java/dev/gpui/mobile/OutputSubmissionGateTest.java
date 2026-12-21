package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/** A delayed write from an old output must not advance the new output's clock. */
public final class OutputSubmissionGateTest {
    private static void require(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        OutputIdentityGate gate = new OutputIdentityGate();
        JobClockFence fence = new JobClockFence();
        Object oldTrack = new Object(), newTrack = new Object();
        AtomicReference<Object> track = new AtomicReference<>(oldTrack);
        AtomicInteger submitted = new AtomicInteger();
        fence.bind(1, oldTrack);
        CountDownLatch entered = new CountDownLatch(1), release = new CountDownLatch(1);
        AtomicBoolean result = new AtomicBoolean(true);
        Thread oldWriter = new Thread(() -> result.set(PcmWriteLoop.write(20, 10,
            (offset, count) -> {
                if (offset == 10) {
                    entered.countDown();
                    try { release.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
                }
                return count;
            }, () -> false, () -> track.get() != oldTrack,
            count -> gate.updateIf(() -> track.get() == oldTrack, () -> submitted.addAndGet(count)),
            () -> 0L, revision -> true, () -> 0L)));
        oldWriter.start();
        require(entered.await(2, TimeUnit.SECONDS), "second write did not start");
        require(fence.sample(1, track::get, submitted::get) == 10,
            "partial submission was not visible before the whole write returned");
        gate.publish(() -> { submitted.set(0); track.set(newTrack); fence.bind(2, newTrack); });
        release.countDown();
        oldWriter.join(2000);
        require(!oldWriter.isAlive(), "old writer did not finish");
        require(!result.get(), "old writer did not observe replacement");
        require(submitted.get() == 0, "old write changed the replacement counter");
        require(fence.sample(1, track::get, submitted::get) == -1, "old job could read replacement output");
        require(fence.sample(2, track::get, submitted::get) == 0, "new job inherited old submission");

        boolean accepted = PcmWriteLoop.write(10, 10, (offset, count) -> count,
            () -> false, () -> track.get() != newTrack,
            count -> gate.updateIf(() -> track.get() == newTrack, () -> submitted.addAndGet(count)),
            () -> 0L, revision -> true, () -> 0L);
        require(accepted && submitted.get() == 10, "current output was not counted");
        require(fence.sample(2, track::get, submitted::get) == 10, "new job could not sample its own output");
    }
}
