package dev.gpui.mobile;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.BooleanSupplier;
import java.util.function.IntConsumer;

/** Standalone host test: javac PcmWriteLoop.java PcmWriteLoopTest.java && java ...PcmWriteLoopTest. */
public final class PcmWriteLoopTest {
    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
    private static boolean write(int total, int maxChunk, PcmWriteLoop.Writer writer,
            BooleanSupplier paused, BooleanSupplier cancelled, IntConsumer accepted) {
        return PcmWriteLoop.write(total, maxChunk, writer, paused, cancelled, accepted,
            () -> 0, ignored -> true, () -> 0);
    }

    public static void main(String[] args) throws Exception {
        AtomicInteger calls = new AtomicInteger();
        AtomicInteger accepted = new AtomicInteger();
        List<Integer> offsets = new ArrayList<>();
        boolean complete = write(1000, 240, (offset, count) -> {
            require(count <= 240, "oversized write");
            offsets.add(offset);
            if (calls.getAndIncrement() == 0) return 0;
            return Math.min(count, 73);
        }, () -> false, () -> false, accepted::addAndGet);
        require(complete && accepted.get() == 1000, "partial writes lost frames");
        require(offsets.get(0) == 0 && offsets.get(1) == 0 && offsets.get(2) == 73,
                "zero/partial write advanced the wrong offset");

        AtomicBoolean cancel = new AtomicBoolean();
        accepted.set(0);
        complete = write(1000, 240, (offset, count) -> count,
                () -> false, cancel::get, count -> { accepted.addAndGet(count); cancel.set(true); });
        require(!complete && accepted.get() == 240, "cancellation did not stop future writes");

        AtomicInteger pauses = new AtomicInteger();
        complete = write(3, 2, (offset, count) -> {
            require(pauses.get() >= 3, "write occurred while paused"); return count;
        }, () -> pauses.getAndIncrement() < 3, () -> false, count -> {});
        require(complete, "pause did not resume");
        require(!write(4, 2, (offset, count) -> -6,
                () -> false, () -> false, count -> {}), "output error accepted");
        require(!write(4, 2, (offset, count) -> count + 1,
                () -> false, () -> false, count -> {}), "invalid count accepted");

        Thread.currentThread().interrupt();
        require(!write(1, 1, (offset, count) -> 0,
                () -> false, () -> false, count -> {}), "thread interrupt ignored");
        require(Thread.interrupted(), "interrupt flag not restored");

        AtomicLong clock = new AtomicLong();
        AudioPlaybackControl control = new AudioPlaybackControl();
        AtomicInteger waits = new AtomicInteger();
        accepted.set(0);
        boolean stalled = PcmWriteLoop.write(1, 1, (offset, count) -> 0,
            control::isPaused, () -> false, accepted::addAndGet, control::revision,
            control::isCurrentUnpaused, clock::get, () -> { waits.incrementAndGet(); clock.addAndGet(30_000); return true; });
        require(!stalled && accepted.get() == 0 && clock.get() == AudioStallWatchdog.STALL_TIMEOUT_MS,
            "repeated zero writes must time out without accepting frames");

        clock.set(0); waits.set(0); calls.set(0); accepted.set(0);
        boolean resumed = PcmWriteLoop.write(2, 1, (offset, count) -> {
            int call = calls.getAndIncrement();
            return call == 2 || call == 4 ? count : 0;
        }, control::isPaused, () -> false, accepted::addAndGet, control::revision,
            control::isCurrentUnpaused, clock::get, () -> {
                switch (waits.getAndIncrement()) {
                    case 0: clock.set(110_000); control.pause(() -> {}); break;
                    case 1: clock.set(400_000); require(control.resume(() -> true), "resume"); break;
                    case 2: clock.set(510_000); break;
                    default: clock.set(620_000); break;
                }
                return true;
            });
        require(resumed && accepted.get() == 2, "paused time or continuing partial writes must not time out");

        clock.set(0); waits.set(0); calls.set(0); accepted.set(0);
        boolean racing = PcmWriteLoop.write(1, 1, (offset, count) -> calls.getAndIncrement() < 2 ? 0 : count,
            control::isPaused, () -> false, accepted::addAndGet, control::revision,
            expected -> {
                // Simulate a complete pause/resume between the stale sample and
                // the synchronized timeout check.
                control.pause(() -> {});
                require(control.resume(() -> true), "race resume");
                return control.isCurrentUnpaused(expected);
            }, clock::get, () -> { clock.set(AudioStallWatchdog.STALL_TIMEOUT_MS); waits.incrementAndGet(); return true; });
        require(racing && accepted.get() == 1 && waits.get() == 2,
            "pause/resume racing the timeout must not drop audio");

        clock.set(0); cancel.set(false); calls.set(0);
        boolean cancelledWhileFull = PcmWriteLoop.write(1, 1, (offset, count) -> 0,
            () -> false, cancel::get, count -> {}, () -> 0, ignored -> true,
            clock::get, () -> { calls.incrementAndGet(); cancel.set(true); return true; });
        require(!cancelledWhileFull && calls.get() == 1,
            "cancellation must stop a full output after one wait without waiting for the timeout");

        // Paused output uses the control-notified wait rather than the 5 ms
        // full-queue backoff. Resuming then continues without losing frames.
        control.pause(() -> {}); accepted.set(0); calls.set(0);
        boolean pausedWait = PcmWriteLoop.writeWithPauseWait(1, 1, (offset, count) -> count,
            control::isPaused, () -> false, accepted::addAndGet, control::revision,
            control::isCurrentUnpaused, clock::get, () -> {
                calls.incrementAndGet();
                return control.resume(() -> true);
            });
        require(pausedWait && calls.get() == 1 && accepted.get() == 1,
            "paused write must use the pause waiter and preserve PCM");

        // Stop must remain bounded even if nobody resumes a paused track.
        control.pause(() -> {}); cancel.set(false);
        CountDownLatch waiting = new CountDownLatch(1);
        AtomicBoolean cancellationResult = new AtomicBoolean(true);
        Thread pausedWriter = new Thread(() -> cancellationResult.set(PcmWriteLoop.writeWithPauseWait(
            1, 1, (offset, count) -> count, control::isPaused, cancel::get, count -> {},
            control::revision, control::isCurrentUnpaused, clock::get, () -> {
                waiting.countDown();
                return control.awaitResume();
            })));
        pausedWriter.setDaemon(true);
        pausedWriter.start();
        require(waiting.await(1, TimeUnit.SECONDS), "paused worker did not begin waiting");
        cancel.set(true);
        pausedWriter.join(1500);
        require(!pausedWriter.isAlive() && !cancellationResult.get(),
            "cancellation must finish without requiring resume");
    }
}
