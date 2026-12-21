# Playback control accessibility actions

The footer speed choices handle accessibility clicks directly, with a check that the speed menu is still open. This complements the direct actions on the footer and chapter controls.

The debug APK (SHA-256 `25920c93d487079eb9da7b50ee4fa84b91802bc5917dde85dca17a77e341888f`) ran on a disposable silent Android 15 x86-64 emulator with ARM translation at 320 × 640 dp. The [test](PlayerControlsTest.java) uses the synthetic two-chapter [book](book.json) and [library](library.json). It performed accessibility clicks to move to the last chapter and back, selected 1.5× playback speed, then skipped forward and back and checked the chapter slider's sentence value. The [test output](test-result.txt) passed and the crash buffer was empty.

This validates the exposed accessibility node actions and current UI state, not TalkBack itself or audible output. It does not verify real-device behavior, stale overlay actions, sustained playback at the new rate, word timing, or complete app parity.
