# Chapter track keyboard controls

The focused Android chapter slider handles Right/Up as next sentence and
Left/Down as previous sentence. It uses the existing slider seek actions and
validates the book, chapter and modal state before changing position. Modified
arrow keys are left to their normal handlers.

The normal APK SHA-256
`f69a0ba70d0e0a35cb6314477fa8def4adad93a5bc40bd1479ec885c65e0e4f6`
was run on a disposable Android 15 x86-64 emulator using ARM translation, at
320 × 640, with a synthetic 24-sentence book and no voice model. The test
observed the unfocused global Down shortcut advance 1 → 2, focused the slider,
then observed Right 2 → 3, Left 3 → 2 and Down 2 → 1. It reported both its
explicit pass marker and `OK (1 test)`. The sampled crash buffer was empty.

This does not validate playback while seeking, held keys, modifier keys,
spoken TalkBack, other controls or physical-device behavior. The Moto was not
connected. The saved runner expects `/tmp/narrator-slider-key/test.jar`, which
must include both the test classes and the legacy `android.test.RepetitiveTest`
shim from the timeline-a11y test.
