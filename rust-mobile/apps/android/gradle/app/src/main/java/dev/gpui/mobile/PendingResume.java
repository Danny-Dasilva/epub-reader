package dev.gpui.mobile;

/** One deferred resume, owned by a specific playback job. */
final class PendingResume {
    private volatile long job;
    void arm(long current) { job = current; }
    void cancel() { job = 0; }
    boolean isFor(long current) { return current != 0 && job == current; }
    boolean take(long current) {
        if (!isFor(current)) return false;
        job = 0;
        return true;
    }
}
