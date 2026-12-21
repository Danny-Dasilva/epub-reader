package dev.gpui.mobile;

import java.util.function.BooleanSupplier;
import java.util.function.Supplier;

/** Fences delayed focus callbacks against replacement and successful resume. */
final class FocusLossGate {
    private long generation;
    private long revision;

    static final class Ticket {
        final long generation;
        final long revision;
        Ticket(long generation, long revision) { this.generation = generation; this.revision = revision; }
    }

    synchronized long advance() { revision++; return ++generation; }

    synchronized Ticket capture(long expected) {
        return generation == expected ? new Ticket(generation, revision) : null;
    }

    /** Only a successful resume invalidates losses already waiting for delivery. */
    synchronized boolean resume(BooleanSupplier action) {
        if (!action.getAsBoolean()) return false;
        revision++;
        return true;
    }

    /** Detach resources atomically; potentially blocking cleanup runs later. */
    synchronized <T> T stop(Supplier<T> detach) {
        revision++;
        generation++;
        return detach.get();
    }

    /** A stale owner must not invalidate focus or detach its replacement. */
    synchronized <T> T stopIfPresent(Supplier<T> detach) {
        T detached = detach.get();
        if (detached != null) {
            revision++;
            generation++;
        }
        return detached;
    }

    synchronized boolean runIfCurrent(Ticket ticket, Runnable action) {
        if (ticket == null || generation != ticket.generation || revision != ticket.revision) return false;
        action.run();
        return true;
    }
}
