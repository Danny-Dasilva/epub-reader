package dev.gpui.mobile;

import java.util.function.BooleanSupplier;
import java.util.function.LongSupplier;

/** Serializes track start with media-session pause and resume commands. */
final class AudioPlaybackControl {
    private volatile boolean paused;
    // Lets the output watchdogs notice a pause/resume even if both happened
    // between two samples (for example while the process was suspended).
    private volatile long revision;
    private boolean rateChanging;
    private final LongSupplier monotonicMillis;
    private final ActivePlaybackClock activeClock = new ActivePlaybackClock();
    private boolean activeClockReady;
    AudioPlaybackControl() { this(() -> java.util.concurrent.TimeUnit.NANOSECONDS.toMillis(System.nanoTime())); }
    AudioPlaybackControl(LongSupplier monotonicMillis) { this.monotonicMillis = monotonicMillis; }
    /** Nonblocking with respect to platform start/pause/rate operations. */
    long activeElapsedMillis() {
        synchronized (revisionFence) {
            return activeClockReady ? activeClock.sample(monotonicMillis.getAsLong()) : 0;
        }
    }
    // Kept separate from the control monitor: platform play/pause can block.
    private final Object revisionFence = new Object();
    // Platform pause/play calls run under this object's control lock. Keep the
    // worker's timed wait separate so a stalled platform call cannot stop it
    // checking cancellation.
    private final Object resumeSignal = new Object();

    boolean isPaused() { return paused; }
    long revision() { return revision; }
    synchronized void reset() {
        synchronized (revisionFence) {
            revision++; paused = false;
            activeClock.reset(monotonicMillis.getAsLong(), true); activeClockReady = true;
        }
        signalResume();
    }
    /** Reject a sample crossing a control transition without regressing the clock. */
    long observePosition(long expectedRevision, long candidate, PresentedFrameClock clock, long submitted) {
        synchronized (revisionFence) {
            return clock.observe(revision == expectedRevision && !rateChanging ? candidate : 0, submitted);
        }
    }
    /** Qualify a clock calculation after platform reads have returned. */
    long runningClockSample(long expectedRevision, long fallback, LongSupplier calculate) {
        synchronized (revisionFence) {
            return revision == expectedRevision && !rateChanging && !paused ? calculate.getAsLong() : fallback;
        }
    }
    /** Wait without polling while paused; bounded wakeup keeps cancellation responsive. */
    boolean awaitResume() {
        synchronized (resumeSignal) {
            if (!paused) return true;
            try { resumeSignal.wait(100); return true; }
            catch (InterruptedException error) { Thread.currentThread().interrupt(); return false; }
        }
    }
    private void signalResume() {
        synchronized (resumeSignal) { resumeSignal.notifyAll(); }
    }
    /** Linearize an output timeout against pause/resume transitions. */
    synchronized boolean isCurrentUnpaused(long expectedRevision) {
        return !paused && revision == expectedRevision;
    }
    synchronized void pause(Runnable pauseTrack) {
        synchronized (revisionFence) { paused = true; revision++; }
        try { pauseTrack.run(); }
        finally {
            synchronized (revisionFence) {
                if (activeClockReady) activeClock.transition(monotonicMillis.getAsLong(), false);
            }
        }
    }
    synchronized boolean resume(BooleanSupplier resumeTrack) {
        if (!resumeTrack.getAsBoolean()) return false;
        synchronized (revisionFence) {
            revision++; paused = false;
            if (activeClockReady) activeClock.transition(monotonicMillis.getAsLong(), true);
        }
        signalResume();
        return true;
    }
    /** Serialize a rate change with start and pause/resume. A position sampled
     * across the platform call is discarded, even when the change fails.
     * The caller must run potentially blocking platform work off the UI thread.
     */
    synchronized boolean changeRate(BooleanSupplier applyRate) {
        synchronized (revisionFence) { rateChanging = true; revision++; }
        try { return applyRate.getAsBoolean(); }
        finally { synchronized (revisionFence) { rateChanging = false; revision++; } }
    }

    /** Serialize app volume with track start, pause and resume. */
    synchronized boolean changeVolume(BooleanSupplier applyVolume) {
        return applyVolume.getAsBoolean();
    }

    /** A session paused during synthesis must not take focus on track setup. */
    synchronized boolean acquireFocusForStart(BooleanSupplier requestFocus) {
        return paused || requestFocus.getAsBoolean();
    }
    synchronized void start(Runnable playTrack) {
        if (!paused) playTrack.run();
    }
}
