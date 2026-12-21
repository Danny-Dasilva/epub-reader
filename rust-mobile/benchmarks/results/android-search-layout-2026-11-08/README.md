# Search layout check

The search layout now collapses secondary settings until search closes, bounds
the portrait results list to 120 logical pixels (60 in compact layout), and
allows the reading pane to shrink. Compact mode hides the More controls button
while search is open because its panel is temporarily unavailable.

On Android 15/API 35 emulator-5580, searching the existing test book for `test`
returned ten results. In portrait the results, reading text, sentence controls,
and bottom player were visible (`portrait.png`); the results list scrolled and
pagination advanced to results 9–10 (`portrait-scrolled.png`,
`portrait-page2.png`). In landscape the bottom player and reading text were
visible and the results list scrolled to the second item (`landscape.png`,
`landscape-scrolled.png`). Tapping Open in the landscape player launched the
document picker.

The optimized Android build and APK packaging passed for the captured layout.
The compact More controls button was then hidden during search and passed an
Android cargo check, but was not reinstalled or visually retested. This is a
manual touch check, not TalkBack validation. The normal Android build can still
have controls covered while the software keyboard is open; the IME viewport
prototype remains separate and opt-in. Physical devices, very short windows,
large system font scales, and multiple Android versions remain untested.
Original installed APK, staged JNI/APK, auto-rotation, and test-library JSON
were restored; the library backup and restored data had matching SHA-256.
