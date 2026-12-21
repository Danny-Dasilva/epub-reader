package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;

/** Host tests for the end-of-stream threshold decision and paused drain. */
public final class AudioShortStreamStartTest {
    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    public static void main(String[] args) {
        AtomicInteger threshold = new AtomicInteger(12_000), updates = new AtomicInteger();
        java.util.function.IntConsumer set = value -> { threshold.set(value); updates.incrementAndGet(); };
        require(AudioShortStreamStart.adjust(1_000, 0, () -> true, threshold::get, set), "short stream");
        require(threshold.get() == 1_000 && updates.get() == 1, "use existing frames without padding");
        threshold.set(12_000); updates.set(0);
        require(AudioShortStreamStart.adjust(12_000, 0, () -> true, threshold::get, set), "full buffer");
        require(AudioShortStreamStart.adjust(1_000, 1, () -> true, threshold::get, set), "already started");
        require(AudioShortStreamStart.adjust(0, 0, () -> true, threshold::get, set), "empty stream");
        require(updates.get() == 0, "ordinary streams must not be changed");
        require(!AudioShortStreamStart.adjust(1_000, 1_001, () -> true, threshold::get, set),
            "impossible head must leave short-stream startup pending");
        require(!AudioShortStreamStart.adjust(1_000, -1, () -> true, threshold::get, set),
            "negative head must leave short-stream startup pending");
        require(updates.get() == 0, "invalid head must not change threshold");

        AtomicBoolean active = new AtomicBoolean(false);
        require(!AudioShortStreamStart.adjust(1_000, 0, active::get, threshold::get, set), "paused or stale output");
        require(updates.get() == 0, "inactive output was changed");
        active.set(true);
        require(!AudioShortStreamStart.adjust(1_000, 0, active::get,
            () -> { active.set(false); return threshold.get(); }, set), "pause during query");
        require(updates.get() == 0, "cancelled output was changed");
        active.set(true);
        require(AudioShortStreamStart.adjust(1_000, 0, active::get, threshold::get, set), "resume retry");
        require(updates.get() == 1 && threshold.get() == 1_000, "resume must unblock short stream");

        threshold.set(12_000); updates.set(0);
        require(AudioShortStreamStart.adjustTail(50_000, 49_000, () -> true, threshold::get, set), "resumed tail");
        require(threshold.get() == 1_000 && updates.get() == 1, "use unpresented frames for held boundary");
        require(!AudioShortStreamStart.adjustTail(50_000, 50_001, () -> true, threshold::get, set), "invalid tail head");
        require(!AudioShortStreamStart.adjustTail(50_000, 49_000, () -> false, threshold::get, set), "paused tail");
        require(AudioShortStreamStart.adjustTail(50_000, 50_000, () -> true, threshold::get, set), "drained tail");
        require(updates.get() == 1, "invalid, paused and empty tails must not change threshold");

        // Exercise the real drain loop: EOS arrives while paused, then resume
        // permits adjustment and the fake playback head consumes all frames.
        AtomicBoolean paused = new AtomicBoolean(true), handled = new AtomicBoolean();
        AtomicInteger head = new AtomicInteger(), cleanups = new AtomicInteger();
        threshold.set(12_000);
        boolean finished = AudioDrainGate.drainWithPauseWait(
            () -> false,
            () -> {
                if (!handled.get()) handled.set(AudioShortStreamStart.adjust(1_000, head.get(),
                    () -> !paused.get(), threshold::get, threshold::set));
                if (!paused.get() && threshold.get() <= 1_000) head.set(1_000);
                return head.get();
            }, () -> 1_000, paused::get, () -> 0, revision -> !paused.get(), () -> 0,
            () -> true, () -> { paused.set(false); return true; }, cleanups::incrementAndGet);
        require(finished && cleanups.get() == 1, "paused EOS must resume, drain and clean up");

        // Android returns the actual threshold, which can differ from the
        // requested value. The production method reference currently adapts
        // that returning setter to IntConsumer and ignores the return value.
        // Simulate a device that retains a threshold above the queued frames:
        // the helper reports its attempt handled, but this is not proof that
        // AudioTrack started. Only the drain's advancing head can prove that.
        class ClampingOutput {
            int actual = 12_000;
            int set(int requested) { actual = 12_000; return actual; }
        }
        ClampingOutput clamped = new ClampingOutput();
        require(AudioShortStreamStart.adjust(1_000, 0, () -> true, () -> clamped.actual, clamped::set),
            "clamped setter attempt");
        require(clamped.actual > 1_000, "simulated threshold must remain above queued frames");
        AtomicInteger stalledCleanup = new AtomicInteger();
        java.util.concurrent.atomic.AtomicLong clock = new java.util.concurrent.atomic.AtomicLong();
        boolean stalled = AudioDrainGate.drain(
            () -> false, () -> 0, () -> 1_000, () -> false, () -> 0, revision -> true,
            clock::get, () -> { clock.addAndGet(AudioStallWatchdog.STALL_TIMEOUT_MS); return true; },
            stalledCleanup::incrementAndGet);
        require(!stalled && stalledCleanup.get() == 1, "a clamped non-start must fail and clean up after the watchdog");

        // A zero head can also be stale: do not reject/flush the same queued
        // audio before allowing later head progress.
        AtomicInteger laterHead = new AtomicInteger(), delayedCleanup = new AtomicInteger();
        boolean later = AudioDrainGate.drain(
            () -> false, laterHead::get, () -> 1_000, () -> false, () -> 0, revision -> true,
            () -> 0, () -> { laterHead.set(1_000); return true; }, delayedCleanup::incrementAndGet);
        require(later && delayedCleanup.get() == 1, "later progress must still drain without truncation");
    }
}
