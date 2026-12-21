package dev.gpui.mobile;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/** Deterministic host-only tests; this candidate is not wired into playback. */
public final class LegacyShortStreamCandidateTest {
    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
    private static void await(CountDownLatch latch) {
        try {
            if (!latch.await(5, TimeUnit.SECONDS)) throw new AssertionError("timeout");
        } catch (InterruptedException error) { throw new AssertionError(error); }
    }
    private static LegacyShortStreamCandidate.Result run(boolean enabled, AudioPlaybackControl control,
            AtomicBoolean current, AtomicBoolean cancelled, AtomicInteger size, List<String> calls) {
        return LegacyShortStreamCandidate.attempt(enabled, control, 1_000, () -> 0,
            current::get, cancelled::get, size::get,
            value -> { calls.add("resize:" + value); size.set(value); return value; },
            () -> calls.add("pause"), () -> calls.add("play"));
    }
    public static void main(String[] args) throws Exception {
        AudioPlaybackControl control = new AudioPlaybackControl();
        AtomicBoolean current = new AtomicBoolean(true), cancelled = new AtomicBoolean(false);
        AtomicInteger size = new AtomicInteger(12_000);
        List<String> calls = new ArrayList<>();
        require(run(false, control, current, cancelled, size, calls) == LegacyShortStreamCandidate.Result.DISABLED,
            "feature gate");
        require(calls.isEmpty(), "disabled must not touch output");
        require(run(true, control, current, cancelled, size, calls) == LegacyShortStreamCandidate.Result.RESTARTED,
            "short stream recovery");
        require(calls.equals(List.of("resize:1000", "pause", "play")), "operation ordering");

        calls.clear(); size.set(12_000);
        require(LegacyShortStreamCandidate.attempt(true, control, 12_000, () -> 0,
            current::get, cancelled::get, size::get, value -> { calls.add("resize"); return value; },
            () -> calls.add("pause"), () -> calls.add("play")) == LegacyShortStreamCandidate.Result.NOT_NEEDED,
            "a full buffer must retain ordinary startup");
        require(LegacyShortStreamCandidate.attempt(true, control, 1_000, () -> 1,
            current::get, cancelled::get, size::get, value -> { calls.add("resize"); return value; },
            () -> calls.add("pause"), () -> calls.add("play")) == LegacyShortStreamCandidate.Result.NOT_NEEDED,
            "an advancing output must not be restarted");
        require(LegacyShortStreamCandidate.attempt(true, control, 1_000, () -> -1,
            current::get, cancelled::get, size::get, value -> { calls.add("resize"); return value; },
            () -> calls.add("pause"), () -> calls.add("play")) == LegacyShortStreamCandidate.Result.FAILED,
            "a failed head read must not be treated as progress");
        require(calls.isEmpty(), "ordinary and invalid output must not be touched");
        LegacyShortStreamCandidate.Result clamped = LegacyShortStreamCandidate.attempt(true, control, 1_000,
            () -> 0, current::get, cancelled::get, size::get,
            value -> { calls.add("resize:" + value); int result = value == 1_000 ? 2_000 : value; size.set(result); return result; },
            () -> calls.add("pause"), () -> calls.add("play"));
        require(clamped == LegacyShortStreamCandidate.Result.UNSUPPORTED && size.get() == 12_000,
            "clamped buffer must be restored");
        require(calls.equals(List.of("resize:1000", "resize:12000")), "clamped buffer must not restart");

        calls.clear(); control.pause(() -> {});
        require(run(true, control, current, cancelled, size, calls) == LegacyShortStreamCandidate.Result.DEFERRED,
            "user pause must defer");
        require(calls.isEmpty(), "paused output must not be touched");
        require(control.resume(() -> true), "resume");
        current.set(false);
        require(run(true, control, current, cancelled, size, calls) == LegacyShortStreamCandidate.Result.STALE,
            "replaced output must not be touched");
        current.set(true); cancelled.set(true);
        require(run(true, control, current, cancelled, size, calls) == LegacyShortStreamCandidate.Result.CANCELLED,
            "cancelled output must not be touched");
        require(calls.isEmpty(), "stale or cancelled output must not be touched");

        cancelled.set(false); size.set(12_000); calls.clear();
        LegacyShortStreamCandidate.Result staleAfterResize = LegacyShortStreamCandidate.attempt(true, control, 1_000,
            () -> 0, current::get, cancelled::get, size::get,
            value -> { calls.add("resize"); current.set(false); return value; },
            () -> calls.add("pause"), () -> calls.add("play"));
        require(staleAfterResize == LegacyShortStreamCandidate.Result.STALE && calls.equals(List.of("resize")),
            "a replaced track must not be paused or played");

        current.set(true); size.set(12_000);
        CountDownLatch enteredPause = new CountDownLatch(1), releasePause = new CountDownLatch(1);
        CountDownLatch userPauseEntered = new CountDownLatch(1), userPauseFinished = new CountDownLatch(1);
        AtomicReference<LegacyShortStreamCandidate.Result> serialized = new AtomicReference<>();
        Thread recover = new Thread(() -> serialized.set(LegacyShortStreamCandidate.attempt(true, control, 1_000,
            () -> 0, current::get, cancelled::get, size::get, value -> value,
            () -> { enteredPause.countDown(); await(releasePause); }, () -> {})));
        recover.start(); await(enteredPause);
        Thread userPause = new Thread(() -> {
            userPauseEntered.countDown();
            control.pause(() -> {});
            userPauseFinished.countDown();
        });
        userPause.start(); await(userPauseEntered);
        require(!userPauseFinished.await(100, TimeUnit.MILLISECONDS), "user pause bypassed control lock");
        releasePause.countDown(); recover.join(5_000); userPause.join(5_000);
        require(!recover.isAlive() && !userPause.isAlive() && control.isPaused(), "user pause must win after recovery");
        require(serialized.get() == LegacyShortStreamCandidate.Result.RESTARTED, "serialized recovery");
        require(control.resume(() -> true), "resume after user pause");

        cancelled.set(false); size.set(12_000);
        CountDownLatch enteredPlay = new CountDownLatch(1), releasePlay = new CountDownLatch(1);
        AtomicInteger pauses = new AtomicInteger();
        AtomicReference<LegacyShortStreamCandidate.Result> outcome = new AtomicReference<>();
        Thread worker = new Thread(() -> outcome.set(LegacyShortStreamCandidate.attempt(true, control, 1_000,
            () -> 0, current::get, cancelled::get, size::get,
            value -> { size.set(value); return value; }, pauses::incrementAndGet,
            () -> { enteredPlay.countDown(); await(releasePlay); })));
        worker.start(); await(enteredPlay);
        // Cancellation is published without acquiring the playback lock, so
        // this signal remains immediate even while a platform call is stuck.
        cancelled.set(true);
        releasePlay.countDown(); worker.join(5_000);
        require(!worker.isAlive(), "recovery worker stuck");
        require(outcome.get() == LegacyShortStreamCandidate.Result.CANCELLED && pauses.get() == 2,
            "cancel during play must trigger a best-effort post-play pause");

        cancelled.set(false); size.set(12_000); current.set(true);
        LegacyShortStreamCandidate.Result failed = LegacyShortStreamCandidate.attempt(true, control, 1_000,
            () -> 0, current::get, cancelled::get, size::get, value -> value,
            () -> {}, () -> { throw new IllegalStateException("failed"); });
        require(failed == LegacyShortStreamCandidate.Result.FAILED,
            "platform failure must be surfaced for caller cleanup");
    }
}
