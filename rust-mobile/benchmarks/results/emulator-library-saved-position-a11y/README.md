# Library saved-position accessibility

The Continue Reading card's Open action restores saved progress without starting playback. Its accessibility label previously said it opened from the beginning. The label now says it opens at the saved position; Resume's label explicitly says it starts audio.

A disposable, silent Android 15 emulator with ARM translation ran the standard APK `8021116b890f09ab23c2c75d34b0c9dfc2ca8c046311dc16369b5cc550e5327e`, a 320×640 dp viewport, and a synthetic ten-sentence book saved at sentence five. An active UI Automator test found both labeled actions clickable, activated Open, observed sentence five on the chapter slider, and found the Play control in its stopped state. See the [test source](SavedPositionTest.java) and [output](test-result.txt). The crash buffer was empty and the APK passed staged asset, ZIP and signature checks.

This test did not start the Resume action, exercise spoken TalkBack, play audio or use a physical device. The emulator and its private ADB server were stopped.
