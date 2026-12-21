package dev.gpui.mobile;

public final class ImeInsetDeduplicatorTest {
    public static void main(String[] args) {
        ImeInsetDeduplicator samples = new ImeInsetDeduplicator();
        if (!samples.changed(0f) || samples.changed(-0f)) throw new AssertionError("initial zero");
        if (!samples.changed(300f) || samples.changed(300f)) throw new AssertionError("stable inset");
        if (!samples.changed(150f) || !samples.changed(0f)) throw new AssertionError("dismissal");
        if (!new ImeInsetDeduplicator().changed(0f)) throw new AssertionError("new activity initial value");
    }
}
