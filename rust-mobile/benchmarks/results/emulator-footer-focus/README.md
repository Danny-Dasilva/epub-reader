# Player focus actions

The standard debug APK (SHA-256 `4f51df8673498f605bb6dbf54018e5a9ebb7735f7fe51c3b6166d60a98e73515`) ran on a disposable silent Android 15 x86-64 emulator with ARM translation and a synthetic two-chapter book. [The UI Automator test](FooterFocusTest.java) requested accessibility focus and confirmed it moved to Play, both approximate skip buttons, Next chapter, and a playback-speed choice. See [test output](test-result.txt). The crash buffer was empty; the emulator was stopped.

This tests Android accessibility focus actions, not physical keyboard tab order, spoken TalkBack, disabled chapter boundaries, audio playback, a physical device, or complete UI parity.
