package dev.gpui.mobile;

import java.util.concurrent.Executor;
import java.util.concurrent.atomic.AtomicBoolean;

/** Coalesce memory pressure callbacks while a background eviction is pending. */
final class CacheTrimScheduler {
    private final AtomicBoolean pending = new AtomicBoolean();

    void request(Executor executor, Runnable eviction) {
        if (!pending.compareAndSet(false, true)) return;
        try {
            executor.execute(() -> {
                try { eviction.run(); }
                finally { pending.set(false); }
            });
        } catch (RuntimeException | Error failure) {
            pending.set(false);
            throw failure;
        }
    }
}
