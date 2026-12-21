package dev.gpui.mobile;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.atomic.AtomicInteger;

/** Host test: compile this file and CacheTrimScheduler with javac, then run main. */
public final class CacheTrimSchedulerTest {
    private static void check(boolean value) { if (!value) throw new AssertionError(); }
    public static void main(String[] args) {
        CacheTrimScheduler scheduler = new CacheTrimScheduler();
        List<Runnable> tasks = new ArrayList<>();
        AtomicInteger evictions = new AtomicInteger();
        scheduler.request(tasks::add, evictions::incrementAndGet);
        scheduler.request(tasks::add, evictions::incrementAndGet);
        check(tasks.size() == 1 && evictions.get() == 0);
        tasks.remove(0).run();
        check(evictions.get() == 1);
        try { scheduler.request(task -> { throw new RejectedExecutionException(); }, () -> {}); throw new AssertionError(); }
        catch (RejectedExecutionException expected) { }
        scheduler.request(tasks::add, evictions::incrementAndGet);
        check(tasks.size() == 1);
        tasks.remove(0).run();
        check(evictions.get() == 2);
    }
}
