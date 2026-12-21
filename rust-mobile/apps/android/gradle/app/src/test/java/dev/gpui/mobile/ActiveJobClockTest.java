package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicBoolean;

public final class ActiveJobClockTest {
    private static void require(boolean value, String message) { if (!value) throw new AssertionError(message); }
    public static void main(String[] args) throws Exception {
        ActiveJobClock clock = new ActiveJobClock();
        require(clock.sample(1, () -> 5) == -1, "unbound job accepted");
        clock.bind(1);
        AtomicLong currentJob = new AtomicLong(1);
        AtomicBoolean serviceCurrent = new AtomicBoolean(true);
        require(clock.sampleIfCurrent(1, currentJob::get, serviceCurrent::get, () -> 9) == 9, "current service rejected");
        require(clock.sampleIfCurrent(1, currentJob::get, serviceCurrent::get, () -> {
            currentJob.set(2); return 9;
        }) == -1, "replaced service job accepted");
        currentJob.set(1);
        require(clock.sampleIfCurrent(1, currentJob::get, serviceCurrent::get, () -> {
            serviceCurrent.set(false); return 9;
        }) == -1, "destroyed service accepted");
        serviceCurrent.set(true);
        require(clock.sample(1, () -> 10) == 10, "current job rejected");
        require(clock.sample(2, () -> 11) == -1, "other job accepted");
        CountDownLatch entered = new CountDownLatch(1), release = new CountDownLatch(1);
        AtomicLong result = new AtomicLong();
        Thread old = new Thread(() -> result.set(clock.sample(1, () -> {
            entered.countDown();
            try { release.await(); } catch (InterruptedException error) { throw new AssertionError(error); }
            return 25;
        })));
        old.start(); require(entered.await(1, TimeUnit.SECONDS), "sample did not start");
        clock.bind(2); release.countDown(); old.join();
        require(result.get() == -1, "replaced job published old time");
        require(clock.sample(2, () -> 0) == 0, "new job rejected");
        CountDownLatch sameEntered = new CountDownLatch(1), sameRelease = new CountDownLatch(1);
        Thread same = new Thread(() -> result.set(clock.sample(2, () -> {
            sameEntered.countDown();
            try { sameRelease.await(); } catch (InterruptedException error) { throw new AssertionError(error); }
            return 30;
        })));
        same.start(); require(sameEntered.await(1, TimeUnit.SECONDS), "same-id sample did not start");
        clock.bind(2); sameRelease.countDown(); same.join();
        require(result.get() == -1, "rebound same job published old epoch");
    }
}
