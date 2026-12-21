package dev.gpui.mobile;

/** Main-thread bookkeeping for asynchronously delivered playback start intents. */
final class PlaybackJobGate {
    // requestPlayback can snapshot this from the GPUI thread; updates and
    // execution of guarded actions remain on the service main thread.
    private volatile long currentJob;
    private int latestStartId;

    void observeStart(int startId) { latestStartId = startId; }

    boolean isCurrent(long job) { return job != 0 && currentJob == job; }

    long current() { return currentJob; }

    boolean runIfCurrent(long job, Runnable action) {
        if (!isCurrent(job)) return false;
        action.run();
        return true;
    }

    boolean accept(long job, boolean pending) {
        if (job == 0 || !pending) return false;
        currentJob = job;
        return true;
    }

    int complete(long job) {
        if (currentJob != job || job == 0) return 0;
        currentJob = 0;
        return latestStartId;
    }

    int stopIfIdle() { return currentJob == 0 ? latestStartId : 0; }
}
