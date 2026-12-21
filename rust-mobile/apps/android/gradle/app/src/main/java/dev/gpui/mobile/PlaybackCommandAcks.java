package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicLong;

/** Orders posted UI commands and acknowledges execution, including failures. */
final class PlaybackCommandAcks {
    interface Poster { boolean post(Runnable task); }
    private final AtomicLong applied = new AtomicLong();
    private long next;

    synchronized long post(Poster poster, Runnable action) {
        long command = ++next;
        boolean posted = poster.post(() -> {
            try { action.run(); }
            finally { applied.accumulateAndGet(command, Math::max); }
        });
        return posted ? command : 0;
    }

    long applied() { return applied.get(); }
}
