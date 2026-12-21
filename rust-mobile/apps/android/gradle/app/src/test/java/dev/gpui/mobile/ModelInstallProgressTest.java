package dev.gpui.mobile;

/** Host checks: the indicator never presents a per-file value as overall progress. */
public final class ModelInstallProgressTest {
    public static void main(String[] args) {
        ModelInstallProgress progress = new ModelInstallProgress();
        progress.file("model.onnx", 50, 200);
        if (!progress.snapshot().equals("Downloading model.onnx · 25% of this file"))
            throw new AssertionError(progress.snapshot());
        if (!progress.encodedSnapshot().equals("25\nDownloading model.onnx · 25% of this file"))
            throw new AssertionError(progress.encodedSnapshot());
        progress.file("data.zip", 2048, -1);
        if (!progress.snapshot().equals("Preparing data.zip · 2 KiB"))
            throw new AssertionError(progress.snapshot());
        if (!progress.encodedSnapshot().startsWith("-1\n")) throw new AssertionError(progress.encodedSnapshot());
        progress.file("next.onnx", 0, 100);
        if (!progress.snapshot().endsWith("0% of this file")) throw new AssertionError(progress.snapshot());
        progress.file("next.onnx", Long.MAX_VALUE, 1);
        if (!progress.snapshot().endsWith("100% of this file")) throw new AssertionError(progress.snapshot());
        progress.stage("Finishing model installation…");
        if (!progress.snapshot().equals("Finishing model installation…")) throw new AssertionError(progress.snapshot());
        if (!progress.encodedSnapshot().startsWith("-1\n")) throw new AssertionError(progress.encodedSnapshot());

        progress.bundledCopy("Preparing pronunciation data", 3, 10);
        if (!progress.encodedSnapshot().equals("30\nPreparing pronunciation data · 30% copied"))
            throw new AssertionError(progress.encodedSnapshot());
        progress.bundledCopy("Copying bundled Sky", 3, 10);
        if (!progress.encodedSnapshot().equals("30\nCopying bundled Sky · 30% copied"))
            throw new AssertionError(progress.encodedSnapshot());
        progress.bundledCopy("Saving bundled Sky", 10, 10);
        if (!progress.encodedSnapshot().equals("100\nSaving bundled Sky · 100% copied"))
            throw new AssertionError(progress.encodedSnapshot());
        progress.bundledCopy("Copying bundled Sky", 10, -1);
        if (!progress.encodedSnapshot().equals("-1\nCopying bundled Sky"))
            throw new AssertionError(progress.encodedSnapshot());
    }
}
