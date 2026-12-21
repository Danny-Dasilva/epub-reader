package dev.gpui.mobile;

/** Linearizes timer edits against an expiry pause queued on the main thread. */
final class SleepPauseGate {
    private long revision;

    synchronized void setRevision(long value) { revision = value; }

    synchronized boolean runIfCurrent(long expected, Runnable pause) {
        if (revision != expected) return false;
        pause.run();
        return true;
    }
}
