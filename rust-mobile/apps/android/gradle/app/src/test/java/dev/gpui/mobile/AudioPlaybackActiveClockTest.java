package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;

public final class AudioPlaybackActiveClockTest {
    private static void require(boolean condition, String message) { if (!condition) throw new AssertionError(message); }
    public static void main(String[] args) throws Exception {
        AtomicLong now = new AtomicLong(100);
        AudioPlaybackControl control = new AudioPlaybackControl(now::get);
        require(control.activeElapsedMillis() == 0, "clock started before session");
        control.reset(); now.set(200);
        require(control.activeElapsedMillis() == 100, "playing time");
        CountDownLatch entered = new CountDownLatch(1), release = new CountDownLatch(1);
        Thread pause = new Thread(() -> control.pause(() -> {
            entered.countDown();
            try { release.await(); } catch (InterruptedException error) { throw new AssertionError(error); }
        }));
        pause.start(); require(entered.await(1, TimeUnit.SECONDS), "pause not entered");
        now.set(250);
        require(control.activeElapsedMillis() == 150, "clock blocked or stopped before platform pause returned");
        release.countDown(); pause.join(); now.set(900);
        require(control.activeElapsedMillis() == 150, "paused time counted");
        require(!control.resume(() -> false), "denied resume accepted"); now.set(1000);
        require(control.activeElapsedMillis() == 150, "failed resume counted");
        require(control.resume(() -> true), "resume rejected"); now.set(1050);
        require(control.activeElapsedMillis() == 200, "resumed time missing");
        require(control.changeRate(() -> true), "rate change rejected"); now.set(1100);
        require(control.activeElapsedMillis() == 250, "rate change altered elapsed clock");
        control.reset(); now.set(1200);
        require(control.activeElapsedMillis() == 100, "replacement session kept old elapsed time");
    }
}
