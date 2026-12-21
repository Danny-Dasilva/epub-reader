package dev.gpui.mobile;

/** Checks unrelated, overlapping, repeated, and unknown animation callbacks. */
public final class ImeAnimationGateTest {
    public static void main(String[] args) {
        ImeAnimationGate gate = new ImeAnimationGate();
        Object first = new Object(), second = new Object(), unrelated = new Object();
        gate.prepare(unrelated, false);
        if (gate.active() || gate.end(unrelated)) throw new AssertionError("unrelated");
        gate.prepare(first, true);
        gate.prepare(first, true);
        gate.prepare(second, true);
        if (!gate.active() || gate.end(unrelated)) throw new AssertionError("active");
        if (gate.end(first) || !gate.active()) throw new AssertionError("overlap");
        if (!gate.end(second) || gate.active() || gate.end(second)) throw new AssertionError("end");
    }
}
