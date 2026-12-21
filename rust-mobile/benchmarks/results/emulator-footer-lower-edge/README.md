# Lower-edge chapter control taps

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation and a 320 × 640 dp viewport ran the default APK (SHA-256
`f8d016dcfcb111ebbc9e2852df54b9258ed82957610dc2f46a16ddfc78102a6f`).
It used the synthetic [two-chapter book](../emulator-footer-warning/book.json)
without an installed voice.

From [chapter 1](first.png), a tap at (250, 615), near the lower edge of the
next-chapter control, opened [chapter 2](next-lower-edge.png). A tap at
(70, 615) on the previous-chapter control returned to
[chapter 1](previous-lower-edge.png). The gesture navigation indicator is
visible below the player. The sampled crash buffer was empty; the private
emulator and ADB server were stopped after the test.

This checks two points in one viewport and navigation mode. It does not prove
the entire controls are unobstructed, or cover three-button navigation,
landscape, other inset sizes, accessibility, playback or physical phones.
