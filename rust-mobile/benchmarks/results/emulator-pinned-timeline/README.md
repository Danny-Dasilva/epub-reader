# Compact timeline with pinned track

On a disposable Android 15 emulator at 640 × 1280 pixels and 320 dpi, a
synthetic EPUB was opened with no voice installed. The expanded status and
statistics area was scrolled: the track and Details control remained visible
(`scrolled.png`). Tapping the track selected sentence 4 while still scrolled
(`seek.png`), after which the reader reported the expected missing voice.
The Details control then collapsed the panel (`collapsed.png`).

The Android release library, debug APK assembly, feature-disabled Android
release check, and APK asset verifier passed. APK SHA-256:
`62f423bf80f0f6b779a4aee654ec30f1a7fd92ed0544377357fb9a34b6602633`.
This test does not verify sound, word timing, active queue updates, drag
seeking, landscape, large fonts, accessibility, or a physical device.
