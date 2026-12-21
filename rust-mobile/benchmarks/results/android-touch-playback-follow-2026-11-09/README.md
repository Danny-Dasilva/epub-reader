# Held touch during playback-driven word following

On a new, empty Android 15/API 35 x86-64 emulator, the ARM64 debug-only
`benchmark-sentence-tap` APK (SHA-256
`8bebd3ff57768334ad25819b29f42c9ab9efdc62c6be67fb565547b081bb0c10`)
played a synthetic 24-sentence EPUB through local Leokani. The emulator used
ARM translation, host software graphics, and disabled audio. It used its own AVD
and app data; no previous emulator or recovery backup was opened. The test APK
is the earlier touch33 diagnostic, not the current normal-feature APK.

The test staged the existing [synthetic long-paragraph EPUB](../android-word-follow-2026-11-09/fixture.epub)
(SHA-256 `bf678dd29bcd1878a74038595d7b56ff65f884c1a1008129c4d5afa8c20e7770`),
[synthetic library metadata](library-fixture.json), Leokani and eSpeak data on
that disposable emulator. The aligned Leokani model SHA-256 was
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`.
The library title is a test label; the book's internal title is shown in the
screenshots. Its saved sentence text was Golden. The app displayed Playing.

A raw touchscreen DOWN at (180,450) was held until the playback-driven
`follow_scroll` diagnostic appeared, then released at the same coordinates.
The [log](touch-probe.log) records a touch snapshot and raw Started for
`TouchId(2)`, multiple highlight revisions, `follow_scroll`, raw Ended and
recognized tap for the same ID, and explicit `decision=reject`. The
[before](before.png) and [after](after.png) screenshots show playback and an
active word highlight. This is one observed rejection during actual
playback-follow scrolling; there was no artificial scroll callback.

[Result data](result.json) records a 6.3-second hold. Saved sentence index
advanced from 0 to 10 during playback, so the runner intentionally does not
assert unchanged progress or attribute that change to a tap. The diagnostic
`follow_scroll` marker is emitted only after the reader's playback, active
word, current-session, viewport and scroll-position checks. The test does not
measure the actual spoken output, acoustic highlight accuracy, physical-phone
behavior, accessibility, other pointer interactions, or smoothness. No claim
of general correctness or promotion of the default-off tap feature follows.

The [runner](runner.py), SHA-256
`3f69dc0038b2d0054cd6b4973e8091bf5ae2c72b6b2d56cc0a59d6a4f240cb8a`,
was adapted from the synthetic touch runner to avoid assuming progress stays
constant while audio plays. It checks the installed APK hash, synthetic
fixture ID and title, matching raw touch IDs, a touch snapshot, recognized tap,
follow marker and explicit reject. Reproduction requires the earlier touch33
instrumented APK/overlay and local model assets, which are temporary and may
not persist; the runner alone does not build or provision them. The original
normal APK and the prior AVD/data backups were not modified. The fresh emulator
and display were stopped, and only this experiment's AVD data was removed.
