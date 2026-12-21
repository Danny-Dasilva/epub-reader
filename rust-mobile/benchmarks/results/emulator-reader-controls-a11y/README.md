# Reader control accessibility actions

The Android reader handles accessibility clicks directly on chapter statistics, playback speed, chapter navigation, skip controls, and settings. Handlers check current reader and modal state before acting.

The debug APK (SHA-256 `a80bde8e9e740f150d7d580373805f6f25fda47806f4bb7a8112301f3ed19cf3`) was run on a disposable silent Android 15 x86-64 emulator with ARM translation at 320 × 640 dp. [ReaderControlsTest.java](ReaderControlsTest.java) performed accessibility clicks to expand and collapse chapter statistics and open and close settings. The [test output](test-result.txt) passed; the crash buffer was empty. A separate run of the earlier [playback regression](../emulator-direct-play-a11y/ResumeRepeatTest.java) passed five pause and resume cycles; its output is [here](../emulator-reader-controls-a11y-regression/test-result.txt).

This checks accessibility node actions, not TalkBack itself. Speed, chapter navigation, skip controls, stale overlay actions, actual sound, and the physical Moto remain untested in this build. It does not establish full app parity or usability.
