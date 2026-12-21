# Missing voice recovery

On a disposable Android 15 emulator (720 × 1604, 280 dpi, audio disabled),
imported a synthetic EPUB with Auto selected and no speech model installed.
The stopped reader displayed the missing-voice message and Install Sky voice
action. After Play failed, the same action installed the bundled voice,
cleared the error, and resumed background preparation. Pressing Play advanced
to sentence 2; the reader warned that the optional word-timing model was
missing. The emulator test did not assess audible output or alignment accuracy.

An initial build repeated the same error in two places after Play. After fixing
that duplication, the final build was installed over the test build, the test
voice was removed in the disposable emulator, and Play showed one error and
one install action (final-error.png). The earlier installation and playback
screens are installed.png and playing-later.png. Cancellation and installer
failure were not exercised.

The default Android release library built successfully, the feature-disabled
Android release check passed, and the APK asset verification passed. The final
debug APK SHA-256 is
`1f988dc1337b1296337cd492faca1ca5960f1b6eb6dd2b295d4d4f8164143ce2`.
This is not a physical-phone or acoustic validation.
