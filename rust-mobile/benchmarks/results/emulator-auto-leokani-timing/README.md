# Auto-selected Leokani and timing preference

When Auto has resolved to Leokani, changing the precise word-timing preference now preserves its current playback or stopped chapter preparation. Leokani supplies its own timings and does not use this alignment preference. If the selected engine has not resolved, the existing conservative invalidation remains.

The standard debug APK (SHA-256 `9f5069632de9aabdb64cf28d6eb81abc56ea5a9af2af45eb2a61f01e6432be47`) ran on a disposable silent Android 15 x86-64 emulator with ARM translation and Leokani as the only installed voice. [The UI Automator test](AutoLeokaniTimingTest.java) observed one retained sentence before and after changing the setting while stopped, then started and paused playback, changed the setting again, and observed that Resume remained available. See [test output](test-result.txt). The crash buffer was empty and the emulator was stopped. The normal release build, no-default-features Android check and APK archive check passed.

The observed retained count does not prove reuse of a specific PCM buffer. This test does not establish uninterrupted audible playback while actively speaking, actual word timing, races while Auto is unresolved, other voices, or physical-device performance.
