package dev.gpui.mobile;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;

/** Focus acquisition, cancellation and failed output resume are serialized. */
public final class AudioResumeGateTest {
    private static void require(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void main(String[] args) {
        AtomicBoolean cancelled = new AtomicBoolean(false), focusHeld = new AtomicBoolean(false);
        AtomicInteger plays = new AtomicInteger(), abandoned = new AtomicInteger();
        Runnable abandon = () -> { focusHeld.set(false); abandoned.incrementAndGet(); };
        require(!AudioResumeGate.resume(cancelled::get, () -> false, plays::incrementAndGet, abandon), "denied focus accepted");
        require(plays.get() == 0 && abandoned.get() == 0, "denied focus unexpectedly played or abandoned");

        FocusLossGate gate = new FocusLossGate();
        AudioPlaybackControl control = new AudioPlaybackControl();
        control.pause(() -> {});
        long generation = gate.advance();
        FocusLossGate.Ticket loss = gate.capture(generation);
        boolean failed = gate.resume(() -> control.resume(() -> AudioResumeGate.resume(
            cancelled::get, () -> { focusHeld.set(true); return true; },
            () -> { throw new IllegalStateException("output unavailable"); }, abandon)));
        require(!failed && control.isPaused(), "failed play cleared paused state");
        require(!focusHeld.get() && abandoned.get() == 1, "failed play retained focus");
        require(gate.runIfCurrent(loss, () -> {}), "failed resume invalidated pending focus loss");

        require(!AudioResumeGate.resume(cancelled::get,
            () -> { focusHeld.set(true); cancelled.set(true); return true; }, plays::incrementAndGet, abandon),
            "interruption during focus request accepted");
        require(!focusHeld.get() && abandoned.get() == 2 && plays.get() == 0, "interrupted resume retained focus or played");
        cancelled.set(false);
        require(!AudioResumeGate.resume(cancelled::get, () -> { throw new SecurityException("denied"); },
            plays::incrementAndGet, abandon), "throwing request accepted");
        require(abandoned.get() == 2, "unacquired focus was abandoned");

        loss = gate.capture(generation);
        require(gate.resume(() -> control.resume(() -> AudioResumeGate.resume(cancelled::get,
            () -> { focusHeld.set(true); return true; }, plays::incrementAndGet, abandon))), "valid resume failed");
        require(!control.isPaused() && focusHeld.get() && plays.get() == 1, "valid resume state incorrect");
        require(!gate.runIfCurrent(loss, () -> {}), "successful resume did not invalidate stale loss");

        require(!AudioResumeGate.resume(() -> false, () -> true,
            () -> { throw new IllegalStateException("play"); },
            () -> { throw new SecurityException("abandon"); }), "cleanup exception changed failure result");
    }
}
