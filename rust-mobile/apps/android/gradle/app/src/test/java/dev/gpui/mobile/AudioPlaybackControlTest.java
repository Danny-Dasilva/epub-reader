package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;

public final class AudioPlaybackControlTest {
    private static void require(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        AudioPlaybackControl control = new AudioPlaybackControl();
        AtomicBoolean playing = new AtomicBoolean();
        CountDownLatch starting = new CountDownLatch(1), finishStart = new CountDownLatch(1);
        Thread start = new Thread(() -> control.start(() -> {
            starting.countDown();
            try { finishStart.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
            playing.set(true);
        }));
        start.start();
        starting.await();
        Thread controls = new Thread(() -> {
            control.pause(() -> playing.set(false));
            control.resume(() -> { playing.set(true); return true; });
        });
        controls.start();
        finishStart.countDown();
        start.join(); controls.join();
        require(playing.get() && !control.isPaused(), "start and pause/resume left track stopped");

        // Volume changes must not race the track's start operation, and must
        // not disturb the presentation-clock revision or pause state.
        CountDownLatch volumeStart = new CountDownLatch(1), volumeRelease = new CountDownLatch(1);
        CountDownLatch volumeApplied = new CountDownLatch(1);
        Thread volumeBlockingStart = new Thread(() -> control.start(() -> {
            volumeStart.countDown();
            try { volumeRelease.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
        }));
        long volumeRevision = control.revision();
        volumeBlockingStart.start();
        require(volumeStart.await(1, TimeUnit.SECONDS), "volume test start did not enter");
        Thread volumeChange = new Thread(() -> control.changeVolume(() -> { volumeApplied.countDown(); return true; }));
        volumeChange.start();
        require(!volumeApplied.await(50, TimeUnit.MILLISECONDS), "volume changed during track start");
        volumeRelease.countDown();
        volumeBlockingStart.join(); volumeChange.join();
        require(volumeApplied.getCount() == 0 && control.revision() == volumeRevision && !control.isPaused(),
            "volume change altered the clock or playback state");
        control.pause(() -> {});
        require(control.changeVolume(() -> true) && control.isPaused(), "volume change resumed a paused track");
        require(!control.changeVolume(() -> false) && control.isPaused(), "rejected volume change altered pause");
        require(control.resume(() -> true), "resume after volume test failed");

        long beforeRate = control.revision();
        require(control.changeRate(() -> true), "successful rate change rejected");
        require(control.revision() != beforeRate && !control.isPaused(), "rate change must fence samples and preserve play state");
        control.pause(() -> playing.set(false));
        long pausedRateRevision = control.revision();
        require(!control.changeRate(() -> false), "failed rate change reported success");
        require(control.isPaused() && control.revision() != pausedRateRevision, "failed rate change must fence samples and preserve pause");
        require(control.resume(() -> { playing.set(true); return true; }), "resume after rate test failed");

        CountDownLatch rateEntered = new CountDownLatch(1), releaseRate = new CountDownLatch(1);
        Thread changing = new Thread(() -> control.changeRate(() -> {
            rateEntered.countDown();
            try { releaseRate.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
            return true;
        }));
        changing.start();
        require(rateEntered.await(1, TimeUnit.SECONDS), "rate change did not start");
        PresentedFrameClock rateClock = new PresentedFrameClock();
        require(control.observePosition(control.revision(), 50, rateClock, 100) == 0,
            "clock advanced while the rate change was in progress");
        releaseRate.countDown(); changing.join();
        require(control.observePosition(control.revision(), 50, rateClock, 100) == 50,
            "clock failed to resume after rate change");

        try {
            control.changeRate(() -> { throw new IllegalStateException("rejected"); });
            throw new AssertionError("platform exception was swallowed");
        } catch (IllegalStateException expected) {
            require(control.observePosition(control.revision(), 60, rateClock, 100) == 60,
                "clock remained fenced after a rate-change exception");
            require(!control.isPaused(), "rate-change exception altered playback state");
        }

        long beforePause = control.revision();
        control.pause(() -> playing.set(false));
        require(control.revision() != beforePause, "pause must advance the drain revision");
        control.start(() -> playing.set(true));
        require(!playing.get() && control.isPaused(), "paused start played audio");
        long beforeDenied = control.revision();
        require(!control.resume(() -> false) && control.isPaused(), "failed resume cleared pause");
        require(control.revision() == beforeDenied, "failed resume must not advance the drain revision");

        AtomicInteger focusRequests = new AtomicInteger();
        require(control.acquireFocusForStart(() -> { focusRequests.incrementAndGet(); return false; }),
            "paused startup should defer audio focus");
        require(focusRequests.get() == 0, "paused startup requested audio focus");
        require(!control.resume(() -> { focusRequests.incrementAndGet(); return false; }),
            "denied focus must not resume");
        require(control.isPaused() && focusRequests.get() == 1, "denied focus changed pause state");
        require(control.resume(() -> { focusRequests.incrementAndGet(); return true; }),
            "granted focus should allow resume");
        require(control.revision() != beforeDenied, "successful resume must advance the drain revision");
        require(!control.isPaused() && focusRequests.get() == 2, "resume did not request focus");
        require(!control.acquireFocusForStart(() -> { focusRequests.incrementAndGet(); return false; }),
            "playing startup must report denied focus");

        // A resume between the caller's paused sample and the wait must not
        // create a missed notification or leave the worker parked.
        control.pause(() -> {});
        require(control.resume(() -> true), "race resume");
        require(control.awaitResume(), "already resumed wait failed");

        control.pause(() -> {});
        CountDownLatch enteredWait = new CountDownLatch(1), waitFinished = new CountDownLatch(1);
        Thread waiter = new Thread(() -> {
            enteredWait.countDown();
            if (control.awaitResume()) waitFinished.countDown();
        });
        waiter.start();
        require(enteredWait.await(1, TimeUnit.SECONDS), "waiter did not start");
        require(control.resume(() -> true), "waiting resume");
        require(waitFinished.await(1, TimeUnit.SECONDS), "resumed worker did not wake");
        waiter.join();

        control.pause(() -> {});
        Thread.currentThread().interrupt();
        require(!control.awaitResume(), "interrupted pause wait must fail");
        require(Thread.interrupted(), "pause wait must restore the interrupt flag");

        // Platform pause can stall while holding the control monitor. The
        // writer must still wake on its fallback and observe cancellation.
        control.reset();
        CountDownLatch platformPauseEntered = new CountDownLatch(1), releasePlatformPause = new CountDownLatch(1);
        Thread blockedPause = new Thread(() -> control.pause(() -> {
            platformPauseEntered.countDown();
            try { releasePlatformPause.await(); } catch (InterruptedException error) { throw new AssertionError(error); }
        }));
        blockedPause.start();
        require(platformPauseEntered.await(1, TimeUnit.SECONDS), "platform pause did not start");
        CountDownLatch boundedWait = new CountDownLatch(1);
        Thread pausedWorker = new Thread(() -> { if (control.awaitResume()) boundedWait.countDown(); });
        pausedWorker.setDaemon(true);
        pausedWorker.start();
        boolean wokeWithoutControlLock = boundedWait.await(1, TimeUnit.SECONDS);
        releasePlatformPause.countDown();
        blockedPause.join();
        pausedWorker.join(1000);
        require(wokeWithoutControlLock, "pause wait must not block behind the platform control call");

        // A position read begun before a pause and resume must not publish its
        // stale candidate into the clock after those transitions complete.
        control.reset();
        PresentedFrameClock clock = new PresentedFrameClock();
        require(control.observePosition(control.revision(), 40, clock, 100) == 40, "initial position");
        long sampledRevision = control.revision();
        AtomicLong staleResult = new AtomicLong(-1);
        CountDownLatch sampled = new CountDownLatch(1), finishSample = new CountDownLatch(1);
        Thread sampler = new Thread(() -> {
            sampled.countDown();
            try { finishSample.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
            staleResult.set(control.observePosition(sampledRevision, 90, clock, 100));
        });
        sampler.start();
        require(sampled.await(1, TimeUnit.SECONDS), "position sample did not start");
        control.pause(() -> {});
        require(control.resume(() -> true), "position race resume");
        finishSample.countDown();
        sampler.join();
        require(staleResult.get() == 40, "stale sample advanced clock");
        require(clock.lastConfirmed() == 40, "stale position remained in high-water mark");
        require(control.observePosition(control.revision(), 60, clock, 100) == 60, "fresh sample rejected");
        require(control.observePosition(control.revision(), 50, clock, 100) == 60, "position regressed");

        // A platform pause may hang under the control monitor. Position commits
        // use only the short revision fence and must remain independent of it.
        CountDownLatch pauseStarted = new CountDownLatch(1), allowPause = new CountDownLatch(1);
        Thread stalledPause = new Thread(() -> control.pause(() -> {
            pauseStarted.countDown();
            try { allowPause.await(); } catch (InterruptedException e) { throw new AssertionError(e); }
        }));
        stalledPause.start();
        require(pauseStarted.await(1, TimeUnit.SECONDS), "second platform pause did not start");
        CountDownLatch positionFinished = new CountDownLatch(1);
        Thread positionReader = new Thread(() -> {
            control.observePosition(control.revision(), 70, clock, 100);
            positionFinished.countDown();
        });
        positionReader.start();
        boolean positionDidNotBlock = positionFinished.await(1, TimeUnit.SECONDS);
        allowPause.countDown();
        stalledPause.join();
        positionReader.join();
        require(positionDidNotBlock, "position blocked behind platform pause");

        // A failed resume leaves the track paused and does not create a false
        // epoch: a sample taken in that epoch is still a valid paused position.
        long pausedRevision = control.revision();
        require(!control.resume(() -> false), "failed resume unexpectedly succeeded");
        require(control.revision() == pausedRevision, "failed resume changed epoch");
        require(control.observePosition(pausedRevision, 75, clock, 100) == 75,
            "failed resume incorrectly invalidated current sample");

        // A session reset invalidates all outstanding reads, even without an
        // intervening pause. Its old candidate must not contaminate the clock.
        long oldSession = control.revision();
        control.reset();
        require(control.observePosition(oldSession, 99, clock, 100) == 75,
            "reset admitted a sample from the old session");
        require(control.observePosition(control.revision(), 80, clock, 100) == 80,
            "new session rejected its current sample");
    }
}
