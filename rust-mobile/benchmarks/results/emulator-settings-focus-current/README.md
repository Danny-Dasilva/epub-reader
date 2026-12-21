# Settings focus and persistence

The standard debug APK (SHA-256 `90f80d1ff9fbcd434d8b6a83a3e05588ef94c3f9617cb4700a754e45e56f8bad`) ran on a disposable silent Android 15 x86-64 emulator with ARM translation. [The UI Automator test](SettingsFocusTest.java) focused and toggled Follow current sentence, Precise word timing, and Continue in background, then force-stopped and reopened the reader and confirmed the values persisted. See [test output](test-result.txt). The crash buffer was empty and the emulator was stopped.

This verifies accessibility focus actions and one persistence transition for each switch. Search focus controls, physical keyboard tab order, spoken TalkBack, actual background audio, word timing, and physical-device behavior were not tested.
