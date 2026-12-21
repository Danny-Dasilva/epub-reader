package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.BooleanSupplier;
import java.util.function.LongSupplier;

/** Verifies completion, cancellation and head failures all release the track. */
public final class AudioDrainGateTest {
    private static void require(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }
    private static boolean drain(BooleanSupplier cancelled, LongSupplier presented, LongSupplier submitted,
            BooleanSupplier wait, Runnable cleanup) {
        return AudioDrainGate.drain(cancelled, presented, submitted, () -> false, () -> 0, ignored -> true, () -> 0,
            wait, cleanup);
    }

    public static void main(String[] args) {
        AtomicInteger cleaned = new AtomicInteger(), frame = new AtomicInteger();
        boolean ok = drain(() -> false, frame::get, () -> 10,
            () -> { frame.set(10); return true; }, cleaned::incrementAndGet);
        require(ok && cleaned.get() == 1, "completed output must be drained and released");

        // A future head is not evidence that the queued tail was presented.
        // It must neither complete the drain nor become a new watermark.
        cleaned.set(0);
        AtomicInteger reads = new AtomicInteger();
        boolean recovered = drain(() -> false, () -> {
            switch (reads.getAndIncrement()) {
                case 0: return 4;
                case 1: return 100;
                case 2: return 3; // regression after the invalid future head
                default: return 10;
            }
        }, () -> 10, () -> true, cleaned::incrementAndGet);
        require(recovered && reads.get() == 4 && cleaned.get() == 1,
            "invalid and regressed heads must not falsely drain the output");

        cleaned.set(0);
        final long wrap = 1L << 32;
        AtomicLong extended = new AtomicLong(wrap - 5);
        boolean rolled = drain(() -> false, extended::get, () -> wrap + 5,
            () -> { extended.set(wrap + 5); return true; }, cleaned::incrementAndGet);
        require(rolled && cleaned.get() == 1, "extended playback-head wrap must drain normally");

        cleaned.set(0);
        AtomicLong invalidClock = new AtomicLong();
        boolean invalidHead = AudioDrainGate.drain(() -> false, () -> 11, () -> 10,
            () -> false, () -> 0, ignored -> true, invalidClock::get,
            () -> { invalidClock.addAndGet(30_000); return true; }, cleaned::incrementAndGet);
        require(!invalidHead && cleaned.get() == 1 && invalidClock.get() == AudioDrainGate.STALL_TIMEOUT_MS,
            "a persistently invalid head must time out instead of draining");

        cleaned.set(0); invalidClock.set(0);
        boolean invalidEmpty = AudioDrainGate.drain(() -> false, () -> 1, () -> 0,
            () -> false, () -> 0, ignored -> true, invalidClock::get,
            () -> { invalidClock.addAndGet(30_000); return true; }, cleaned::incrementAndGet);
        require(!invalidEmpty && cleaned.get() == 1,
            "an impossible head must not establish even an empty drain");

        cleaned.set(0);
        boolean negativeBound = drain(() -> false, () -> 0, () -> -1,
            () -> { throw new AssertionError("invalid submitted count must fail immediately"); }, cleaned::incrementAndGet);
        require(!negativeBound && cleaned.get() == 1, "invalid submitted count must fail and release");

        cleaned.set(0);
        boolean failed = drain(() -> false,
            () -> { throw new IllegalStateException("track invalidated"); }, () -> 10,
            () -> true, cleaned::incrementAndGet);
        require(!failed && cleaned.get() == 1, "failed position read must release and report failure");

        cleaned.set(0);
        AtomicBoolean cancelled = new AtomicBoolean();
        boolean stopped = drain(cancelled::get, () -> 0, () -> 10,
            () -> { cancelled.set(true); return true; }, cleaned::incrementAndGet);
        require(!stopped && cleaned.get() == 1, "cancelled output must release without finishing");

        // Cancellation may arrive while the platform head read is in flight.
        // Even a final-frame result from that old read must not report that
        // the cancelled output drained normally.
        cleaned.set(0);
        AtomicBoolean cancelledDuringRead = new AtomicBoolean();
        boolean staleFinal = drain(cancelledDuringRead::get, () -> {
            cancelledDuringRead.set(true);
            return 10;
        }, () -> 10, () -> true, cleaned::incrementAndGet);
        require(!staleFinal && cleaned.get() == 1,
            "cancellation during the final head read must win");

        cleaned.set(0);
        boolean interrupted = drain(() -> false, () -> 0, () -> 10,
            () -> false, cleaned::incrementAndGet);
        require(!interrupted && cleaned.get() == 1, "interrupted wait must release without finishing");

        cleaned.set(0);
        AtomicLong clock = new AtomicLong(), head = new AtomicLong(), revision = new AtomicLong();
        AtomicBoolean paused = new AtomicBoolean();
        boolean stalled = AudioDrainGate.drain(() -> false, head::get, () -> 10, paused::get,
            revision::get, expected -> !paused.get() && revision.get() == expected,
            clock::get, () -> { clock.addAndGet(30_000); return true; }, cleaned::incrementAndGet);
        require(!stalled && cleaned.get() == 1 && clock.get() == AudioDrainGate.STALL_TIMEOUT_MS,
            "a persistently stalled active output must time out and release");

        cleaned.set(0); clock.set(0); head.set(0); revision.set(0); paused.set(false);
        AtomicInteger step = new AtomicInteger();
        boolean progresses = AudioDrainGate.drain(() -> false, head::get, () -> 10, paused::get,
            revision::get, expected -> !paused.get() && revision.get() == expected, clock::get, () -> {
                switch (step.getAndIncrement()) {
                    case 0: clock.set(100_000); head.set(1); break; // advancing resets deadline
                    case 1: paused.set(true); revision.incrementAndGet(); clock.set(500_000); break;
                    case 2: paused.set(false); revision.incrementAndGet(); clock.set(900_000); break;
                    case 3: clock.set(1_010_000); head.set(2); break; // less than 120s since resume
                    default: head.set(10); break;
                }
                return true;
            }, cleaned::incrementAndGet);
        require(progresses && cleaned.get() == 1, "progress and paused time must not trigger the watchdog");

        // A pause and resume can both occur between samples. The revision
        // change still discards the elapsed suspended interval.
        cleaned.set(0); clock.set(0); head.set(0); revision.set(0); step.set(0);
        boolean quickTransition = AudioDrainGate.drain(() -> false, head::get, () -> 10, () -> false,
            revision::get, expected -> revision.get() == expected, clock::get, () -> {
                if (step.getAndIncrement() == 0) { clock.set(200_000); revision.addAndGet(2); }
                else head.set(10);
                return true;
            }, cleaned::incrementAndGet);
        require(quickTransition && cleaned.get() == 1, "unobserved pause/resume must reset the watchdog");

        // Pause arriving between the initial state sample and timeout decision
        // must win; the subsequent loop can wait or be cancelled normally.
        cleaned.set(0); clock.set(0); head.set(0); revision.set(0); step.set(0);
        AudioPlaybackControl control = new AudioPlaybackControl();
        AtomicInteger checks = new AtomicInteger();
        boolean racingPause = AudioDrainGate.drain(() -> false, head::get, () -> 10,
            control::isPaused, control::revision, expected -> {
                // Force both transitions after the watchdog's sample but
                // before it can decide to abort.
                if (checks.getAndIncrement() == 0) {
                    control.pause(() -> {});
                    require(control.resume(() -> true), "test resume must succeed");
                }
                return control.isCurrentUnpaused(expected);
            }, clock::get, () -> {
                if (step.getAndIncrement() == 0) clock.set(AudioDrainGate.STALL_TIMEOUT_MS);
                else head.set(10);
                return true;
            }, cleaned::incrementAndGet);
        require(racingPause && cleaned.get() == 1, "racing pause must prevent a stale timeout decision");

        cleaned.set(0); head.set(0); clock.set(0); step.set(0);
        control.pause(() -> {});
        boolean pausedWait = AudioDrainGate.drainWithPauseWait(() -> false, head::get, () -> 10,
            control::isPaused, control::revision, control::isCurrentUnpaused, clock::get,
            () -> { head.set(10); return true; }, () -> {
                step.incrementAndGet();
                return control.resume(() -> true);
            }, cleaned::incrementAndGet);
        require(pausedWait && step.get() == 1 && cleaned.get() == 1,
            "paused drain must use the pause waiter and then complete");
    }
}
