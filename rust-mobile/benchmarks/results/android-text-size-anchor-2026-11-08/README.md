# Text-size scroll anchor check

On Android 15/API 35 emulator-5580, a temporary EPUB contained one long
paragraph with sequential markers. At text size 18, the viewport was scrolled
to Marker03. The installed baseline reset to Marker00 after increasing to 20
(`baseline-before.png`, `baseline-after.png`). With `ListState::remeasure()`,
Marker03 remained near the top at 20 and after returning to 18
(`candidate-before.png`, `candidate-larger.png`, `candidate-smaller.png`).
The normal optimized Android build and debug APK packaging passed.

The test covers a single long paragraph and two sizes; proportional position
does not promise an exact word anchor after line reflow. Playback and other
languages, images, large font changes, and physical devices were not tested.
The fixture was removed, original library JSON was restored byte-for-byte
(verified SHA-256), original APK and staged native library were restored, and
the text size was returned to 18.
