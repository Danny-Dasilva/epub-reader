package dev.gpui.mobile;

/** Standalone host test for delayed service-start and completion ordering. */
public final class PlaybackJobGateTest {
    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    public static void main(String[] args) {
        PlaybackJobGate gate = new PlaybackJobGate();
        gate.observeStart(1);
        require(gate.accept(42, true), "active job should start");
        gate.observeStart(2);
        require(!gate.accept(41, false), "cancelled delayed job must not start");
        require(gate.stopIfIdle() == 0, "stale intent must not stop active service");
        require(gate.complete(41) == 0, "old worker must not complete newer job");
        require(gate.complete(42) == 2, "completion must use latest start id");

        gate.observeStart(3);
        require(!gate.accept(43, false), "cancelled job should be rejected");
        require(gate.stopIfIdle() == 3, "idle stale start should be stopped");

        gate.observeStart(4);
        require(gate.accept(44, true), "first job accepted");
        long requestedJob = gate.current();
        int[] pauses = {0};
        Runnable delayedPause = () -> gate.runIfCurrent(requestedJob, () -> pauses[0]++);
        gate.observeStart(5);
        require(gate.accept(45, true), "new job accepted");
        delayedPause.run();
        require(pauses[0] == 0, "old queued control must not pause replacement job");
        require(gate.runIfCurrent(gate.current(), () -> pauses[0]++), "current queued control should run");
        require(pauses[0] == 1, "current control should execute exactly once");
        require(!gate.isCurrent(44), "stale timer must not pause replacement job");
        require(gate.isCurrent(45), "current timer must target current job");
        require(gate.complete(44) == 0, "old completion must not stop new job");
        require(gate.complete(45) == 5, "new job completes normally");
        require(!gate.isCurrent(45), "completed job must not receive a delayed pause");
        require(!gate.runIfCurrent(45, () -> pauses[0]++), "completed job must reject controls");
    }
}
