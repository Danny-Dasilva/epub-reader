# Audio settings while paused

When a change to voice, generation speed, or precise timing requires a new playback session, the reader now starts the replacement paused at the current sentence. A sentence-level restart may replay part of that sentence when resumed.

The standard debug APK (SHA-256 `acaf09f084b805992166c9d469f9a979237c68fb174065082c81a2cf518851a3`) ran on a disposable silent Android 15 x86-64 emulator with ARM translation and a local Phonon model. [The UI Automator test](PausedSettingTest.java) paused a session, changed precise timing, confirmed Resume remained available, then resumed; see [test output](test-result.txt). Six host navigation tests passed, the APK archive check passed, and the crash buffer was empty. The emulator was stopped.

The [first attempt](first-attempt.txt) found that a single immediate Resume action did not reach the playing state within its wait. The passing test permits repeated Resume attempts while the replacement service starts, so it does not prove first-tap responsiveness. This run does not validate audible output, voice or generation-speed changes, exact within-sentence position, sleep-timer interactions, or physical devices.
