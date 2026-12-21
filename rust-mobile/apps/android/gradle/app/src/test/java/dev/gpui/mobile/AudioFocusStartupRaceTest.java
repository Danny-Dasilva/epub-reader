package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/** A resume concurrent with track preparation must still request audio focus. */
public final class AudioFocusStartupRaceTest {
    private static void await(CountDownLatch latch) {
        try {
            if (!latch.await(5, TimeUnit.SECONDS)) throw new AssertionError("timed out");
        } catch (InterruptedException error) { throw new AssertionError(error); }
    }

    private static void run(boolean resumeBeforeRequestPublication) throws Exception {
        FocusLossGate focusGate = new FocusLossGate();
        AudioPlaybackControl control = new AudioPlaybackControl();
        control.pause(() -> {});
        AtomicReference<Object> manager = new AtomicReference<>(), request = new AtomicReference<>();
        AtomicInteger focusRequests = new AtomicInteger();
        AtomicBoolean resumeResult = new AtomicBoolean();
        CountDownLatch startupBoundary = new CountDownLatch(1), resumeFinished = new CountDownLatch(1);
        Thread startup = new Thread(() -> {
            manager.set(new Object());
            focusGate.advance();
            if (resumeBeforeRequestPublication) {
                startupBoundary.countDown();
                await(resumeFinished);
            }
            request.set(new Object());
            if (!control.acquireFocusForStart(() -> { focusRequests.incrementAndGet(); return true; }))
                throw new AssertionError("startup focus failed");
            if (!resumeBeforeRequestPublication) {
                startupBoundary.countDown();
                await(resumeFinished);
            }
        });
        startup.start();
        await(startupBoundary);
        try {
            resumeResult.set(focusGate.resume(() -> control.resume(() -> {
                Object currentManager = manager.get(), currentRequest = request.get();
                return AudioResumeGate.resume(() -> false,
                    () -> currentManager == null || currentRequest == null || requestFocus(focusRequests),
                    () -> {}, () -> {});
            })));
        } finally { resumeFinished.countDown(); }
        startup.join(5000);
        if (startup.isAlive() || !resumeResult.get() || control.isPaused() || focusRequests.get() != 1)
            throw new AssertionError("resume/start must jointly request focus exactly once");
    }

    private static boolean requestFocus(AtomicInteger calls) {
        calls.incrementAndGet();
        return true;
    }

    public static void main(String[] args) throws Exception {
        run(true);
        run(false);
    }
}
