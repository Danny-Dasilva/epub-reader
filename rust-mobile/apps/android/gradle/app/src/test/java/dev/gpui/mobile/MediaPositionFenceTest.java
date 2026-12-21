package dev.gpui.mobile;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;

/** Track replacement must not attribute an old cached frame to a new track. */
public final class MediaPositionFenceTest {
    public static void main(String[] args) throws Exception {
        Object first = new Object(), second = new Object();
        AtomicReference<Object> current = new AtomicReference<>(first);
        AtomicLong frame = new AtomicLong(24_000), result = new AtomicLong(-1);
        CountDownLatch sampled = new CountDownLatch(1), resume = new CountDownLatch(1);
        Thread reader = new Thread(() -> {
            Object before = current.get();
            long previousFrame = frame.get();
            sampled.countDown();
            try { resume.await(); } catch (InterruptedException e) { Thread.currentThread().interrupt(); return; }
            result.set(MediaPositionFence.millis(before, current.get(), 24_000, previousFrame));
        });
        reader.start(); sampled.await();
        // A new epoch is published after the reader has sampled the old one.
        frame.set(0); current.set(second); resume.countDown(); reader.join();
        if (result.get() != 0) throw new AssertionError("old frame escaped after track replacement");
        if (MediaPositionFence.millis(second, second, 24_000, 12_000) != 500)
            throw new AssertionError("unchanged track lost its cached position");
        if (MediaPositionFence.millis(second, null, 24_000, 12_000) != 0
                || MediaPositionFence.millis(null, null, 24_000, 12_000) != 0
                || MediaPositionFence.millis(second, second, 0, 12_000) != 0)
            throw new AssertionError("invalid or stopped track yielded a position");
        System.out.println("Media position identity fence passed");
    }
}
