# Supplementary chapter progress

On a disposable Android 15 emulator (720 × 1604, 280 dpi, audio disabled),
the synthetic `fixture.epub` contains a linear main chapter followed by an
appendix marked `linear="no"`. The main chapter's last sentence was selected
in the app; the test then stopped the app and changed only that synthetic
bookmark's `sentenceFinished` flag to true in the emulator library. This
simulates a completed position; it does not simulate or verify actual speech.

On reopening, the library showed 50% book progress and the main chapter showed
100% chapter progress with “Narration complete · later chapters available”
(`main.png` and `details.png`). The chapter footer opened the appendix
(`appendix.png`). The original details screen incorrectly called the estimate
“Book left”; a follow-up build renamed it “Narration left” for this situation
(`final-details.png`).

Six host progress tests passed. The Android release library and debug APK built,
and the APK asset verifier passed. Final APK SHA-256:
`e039918632f425fe8a4ba1143671ffa300289af009fc0771e60b8922f16bb983`.
Actual playback completion, audio, navigation under playback, accessibility,
other EPUB structures and physical-device behavior remain unverified.
