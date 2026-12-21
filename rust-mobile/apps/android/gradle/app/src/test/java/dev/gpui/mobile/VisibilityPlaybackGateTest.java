package dev.gpui.mobile;

import static dev.gpui.mobile.VisibilityPlaybackGate.Action.*;

/** Host tests for activity transitions, delayed starts and explicit playback changes. */
public final class VisibilityPlaybackGateTest {
    private static void expect(VisibilityPlaybackGate.Action actual, VisibilityPlaybackGate.Action expected) {
        if (actual != expected) throw new AssertionError("expected " + expected + ", got " + actual);
    }
    public static void main(String[] args) {
        VisibilityPlaybackGate gate = new VisibilityPlaybackGate();
        expect(gate.visibilityChanged(false, false, 11, true), PAUSE);
        expect(gate.visibilityChanged(true, false, 11, false), RESUME);
        // A worker still waiting to prepare can retry the same auto-resume.
        expect(gate.visibilityChanged(true, false, 11, false), RESUME);
        gate.resumeFinished();
        expect(gate.visibilityChanged(true, false, 11, false), NONE);
        expect(gate.visibilityChanged(false, false, 11, false), NONE);
        expect(gate.visibilityChanged(true, false, 11, false), NONE);
        expect(gate.visibilityChanged(false, true, 11, true), NONE);
        expect(gate.visibilityChanged(true, true, 11, true), NONE);
        expect(gate.sessionStarted(false, false, 12), PAUSE);
        expect(gate.visibilityChanged(true, false, 12, false), RESUME);
        gate.resumeFinished();
        expect(gate.visibilityChanged(false, false, 12, true), PAUSE);
        gate.playbackChanged();
        expect(gate.visibilityChanged(true, false, 12, false), NONE);
        expect(gate.visibilityChanged(false, false, 12, true), PAUSE);
        expect(gate.sessionStarted(false, false, 13), PAUSE);
        expect(gate.visibilityChanged(true, false, 12, false), NONE);
        expect(gate.visibilityChanged(false, false, 13, true), PAUSE);
        gate.sessionCompleted(12);
        expect(gate.visibilityChanged(true, false, 13, false), RESUME);
        gate.resumeFinished();
        expect(gate.visibilityChanged(false, false, 13, true), PAUSE);
        gate.sessionCompleted(13);
        expect(gate.visibilityChanged(true, false, 13, false), NONE);
        expect(gate.visibilityChanged(false, false, 13, true), PAUSE);
        expect(gate.visibilityChanged(true, true, 13, false), NONE);
        expect(gate.visibilityChanged(true, false, 13, false), NONE);
    }
}
