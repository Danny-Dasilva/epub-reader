# Android font-scale cold start

A disposable Android 15 x86-64 emulator with ARM translation and silent output ran debug APK SHA-256 `d50480c82c13bf875c5b70bf66c90eba2b184d6d49e72c225c01e920dfd78903`. A synthetic 24-sentence book was opened at 320 × 568 pixels and 160 dpi, with no voice installed.

The app started with Android system font scale set to 1.5×; [the reader capture](reader-cold-1.5.png) shows the first line and transport. Changing system scale to 2× previously clipped the line ([before](reader-live-2.0-before.png)). The updated [2× capture](reader-live-2.0.png) shows the line and transport after reducing oversized line spacing and limiting the scrollable status panel. The status text extends beyond that small panel and requires scrolling. Interface text and rem-based spacing remain capped at 1.25×.

After the scale change, the [chapter-slider accessibility test](font-change-slider-test.txt) accepted forward and backward actions and observed its value 1 → 2 → 1. This does not validate spoken TalkBack, the full statistics panel, playback, other viewports, or a physical device. The emulator and private ADB server were removed after the test.
