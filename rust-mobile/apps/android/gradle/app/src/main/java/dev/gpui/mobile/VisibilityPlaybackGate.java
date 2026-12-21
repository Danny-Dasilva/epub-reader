package dev.gpui.mobile;

/** Main-thread policy for pausing a particular job when the reader is hidden. */
final class VisibilityPlaybackGate {
    enum Action { NONE, PAUSE, RESUME }
    private long resumeJob;

    Action visibilityChanged(boolean visible, boolean allowBackground, long job, boolean playing) {
        if (allowBackground) {
            resumeJob = 0;
            return Action.NONE;
        }
        if (!visible) {
            if (job != 0 && playing) {
                resumeJob = job;
                return Action.PAUSE;
            }
            return Action.NONE;
        }
        boolean resume = resumeJob != 0 && resumeJob == job && !playing;
        if (!resume) resumeJob = 0;
        return resume ? Action.RESUME : Action.NONE;
    }

    Action sessionStarted(boolean visible, boolean allowBackground, long job) {
        resumeJob = 0;
        return visibilityChanged(visible, allowBackground, job, true);
    }

    void resumeFinished() { resumeJob = 0; }
    void playbackChanged() { resumeJob = 0; }
    void sessionCompleted(long job) { if (resumeJob == job) resumeJob = 0; }
}
