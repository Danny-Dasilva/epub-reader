package dev.gpui.mobile;

import java.util.ArrayList;
import java.util.concurrent.atomic.AtomicBoolean;

public final class PlaybackCommandAcksTest {
    private static void check(boolean value) { if (!value) throw new AssertionError(); }
    public static void main(String[] args) {
        PlaybackCommandAcks acks = new PlaybackCommandAcks();
        ArrayList<Runnable> queue = new ArrayList<>();
        AtomicBoolean paused = new AtomicBoolean(false);
        long pause = acks.post(task -> { queue.add(task); return true; }, () -> paused.set(true));
        long resume = acks.post(task -> { queue.add(task); return true; }, () -> paused.set(false));
        check(pause == 1 && resume == 2 && acks.applied() == 0);
        queue.get(0).run();
        check(paused.get() && acks.applied() == pause);
        queue.get(1).run();
        check(!paused.get() && acks.applied() == resume);
        check(acks.post(task -> false, () -> { throw new AssertionError(); }) == 0);
        check(acks.applied() == resume);
        long rejectedResume = acks.post(task -> { queue.add(task); return true; }, () -> { throw new IllegalStateException(); });
        try { queue.get(2).run(); throw new AssertionError(); } catch (IllegalStateException expected) {}
        check(acks.applied() == rejectedResume);
    }
}
