package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;

/** One cancellable reservation covers all stages of a voice installation. */
final class ModelInstallSession {
    interface Work { void run(AtomicBoolean cancelled) throws Exception; }
    private final AtomicReference<AtomicBoolean> active = new AtomicReference<>();

    boolean begin() { return active.compareAndSet(null, new AtomicBoolean()); }
    void cancel() { AtomicBoolean token = active.get(); if (token != null) token.set(true); }
    void abandon() { active.set(null); }

    String run(Work work) {
        AtomicBoolean token = active.get();
        if (token == null) return "No model installation is reserved.";
        try {
            if (token.get()) return "Model installation cancelled";
            work.run(token);
            return token.get() ? "Model installation cancelled" : null;
        } catch (Exception e) {
            return e.getMessage() == null ? e.toString() : e.getMessage();
        } finally {
            active.compareAndSet(token, null);
        }
    }
}
