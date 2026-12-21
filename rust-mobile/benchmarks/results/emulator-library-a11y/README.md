# Library accessibility actions

The library now exposes labelled accessibility buttons for settings, EPUB and backup import, opening and resuming books, and the removal confirmation flow. Its virtualized list also accepts forward and backward accessibility scrolling. The Android accessibility bridge remains opt-in.

A disposable, silent Android 15 x86_64 emulator with ARM translation and a 320 × 640 dp viewport ran a synthetic 12-book library. The [UI Automator test](LibraryA11yTest.java) checked the header action labels, scrolled forward to a visible later card and back to the original position, then scrolled forward again, cancelled that card's removal and opened it. The [test output](test-result.txt) passed and the sampled crash buffer was empty. An earlier attempt selected an off-screen overscan card after scrolling, leaving its confirmation outside the visible test area; that case was not resolved by the passing visible-card test.

The opt-in test APK SHA-256 was `14f8c6ed883868c5a321aacdefd4ffa0e6a3af9af6ef972bc57a2cf7bc3a8da4`. The normal APK was rebuilt and verified (SHA-256 `e7e0ec568c00e99d79086d90ebb28f305a18c5ce253608b72c2d97e0b00362ea`). This is not spoken TalkBack, traversal, full library, lifecycle or physical-device validation. Resume, import and confirmation of actual removal were not activated in this test. The Moto was not used.
