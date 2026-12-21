# Direct playback accessibility action

The playback control now handles accessibility clicks directly instead of relying on a simulated pointer click. The handler ignores actions while settings, search, or the speed menu is open.

The standard debug APK (SHA-256 `471b62c5c134d3ddd9f79ff081a80312cb8453ef856ee1cbdf5f30d0adb68f95`) ran on a disposable silent Android 15 x86-64 emulator with ARM translation and a local Phonon voice. The [test](ResumeRepeatTest.java) completed five pause, timing-change and immediate Resume cycles without waiting for the settings accessibility node to disappear; each showed the playing control for the three-second follow-up. If the underlying Play node was exposed while settings were open, the test also attempted to activate it and checked that playback stayed stopped. See [test output](test-result.txt); the crash buffer was empty.

The test did not record whether that conditional modal branch ran, and does not prove that audio progressed during every cycle. A prior build's [immediate-action failure](../emulator-resume-repeat/first-attempt.txt) was observed once. More repetitions, TalkBack, physical touch and device audio remain unverified.
