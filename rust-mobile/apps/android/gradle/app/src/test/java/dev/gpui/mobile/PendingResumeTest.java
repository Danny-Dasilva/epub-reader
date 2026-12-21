package dev.gpui.mobile;

/** Standalone host checks for replacement and cancellation of deferred resume. */
public final class PendingResumeTest {
    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
    public static void main(String[] args) {
        PendingResume pending = new PendingResume();
        pending.arm(1);
        require(pending.isFor(1), "current job must show pending resume");
        require(!pending.take(2), "old readiness must not affect a different job");
        require(pending.take(1), "ready current job should consume its request");
        require(!pending.take(1), "ready callback must execute at most once");
        pending.arm(2);
        pending.cancel();
        require(!pending.take(2), "pause or navigation must cancel deferred resume");
        pending.arm(3);
        pending.arm(4);
        require(!pending.take(3) && pending.take(4), "replacement owns its own request");
        pending.arm(0);
        require(!pending.isFor(0) && !pending.take(0), "zero is never a job");
    }
}
