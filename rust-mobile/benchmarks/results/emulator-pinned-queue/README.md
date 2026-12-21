# Compact pinned playback queue

On a disposable Android 15 emulator at 640 × 1280 pixels and 320 dpi, a
synthetic EPUB was opened and its bundled Sky voice installed. The timing
model was absent and emulator audio was disabled. With timeline details open,
the statistics were scrolled while playback was starting (`scrolled.png`).
The pinned sentence row remained visible and showed `0 queued`. Playback
advanced from sentence 1 to sentence 2 while the row remained visible
(`advanced.png`); its queue count was still zero.

This verifies visibility of the zero count and sentence change, not a nonzero
queue transition or audible playback. The count uses the existing handoff
queue; retained audio and samples already submitted to the player are separate.
Long sentence counts, large fonts, drag seeking, accessibility and physical
device behavior remain unverified.
The emulator exited with code 134 after the test when interrupted for cleanup;
the captured playback checks preceded that shutdown.

The Android release library, debug APK assembly, feature-disabled release
check and APK asset verification passed. APK SHA-256:
`c5ad05b014a47f7186a8680f82d35354d21d73c00797a99e70ab11e3e82b09ea`.
