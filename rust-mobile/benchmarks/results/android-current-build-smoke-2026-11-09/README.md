# Current Android APK: disposable playback smoke

A freshly created, empty Android 15/API 35 x86-64 emulator used ARM64
translation, software-rendered host graphics, and disabled audio. Its uniquely
named AVD and app-data directory were under `/tmp/narrator-smoke40`; it did
not use any earlier AVD or recovery backup. The isolated normal-feature APK
SHA-256 was `d3c18c7a63136f58378f9c0d8361ad6696689a26944150d57120aaa9aded5812`.
The app showed the synthetic library entry and opened its book. The staged
[synthetic EPUB](../android-word-follow-2026-11-09/fixture.epub) SHA-256 was
`bf678dd29bcd1878a74038595d7b56ff65f884c1a1008129c4d5afa8c20e7770`.

After explicitly selecting Leokani and pressing Play, the reader initially
showed `Loading voice…`; a later capture showed `Playing.` and one visible
word highlight ([image](leokani-later.png)). The staged aligned Leokani model
SHA-256 was `de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`.
This is one visual sample, not a word-boundary accuracy or audible-output test.

After stopping that session and selecting Phonon, the first attempt showed the
global missing-aligner warning ([image](phonon.png)). This was a **test setup
error**: the first CTC seed used the old signed-weight model
`a4249bb7b7bcbe391be19980922b0523c0907e976a9e5d5aabfadb40fcea5058`.
The captured [diagnostic](initial-signed-ctc-warning.log) reported ORT could not
implement its signed ConvInteger node. The app installer instead downloads the
unsigned `model_uint8.onnx` and stores it as `model_int8.onnx`. The disposable
copy was replaced with that exact unsigned model, SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`,
and the app process was force-stopped before restarting to ensure a fresh
model load. The Phonon q8 model was
`a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`;
CTC vocabulary was `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.

With corrected assets, one bounded retry reached `Playback finished.` without
the earlier warning ([image](phonon-unsigned.png)). After resetting only the
synthetic book's progress in the disposable app, a second retry showed
`Playing.` without that warning ([image](phonon-unsigned-active-later.png)).
No active Phonon word highlight was captured in the bounded samples; whether
one was displayed between captures is unknown. These results do not establish
successful phoneme alignment, word timing, acoustic output, latency, playback
continuity, or physical-device behavior. Voice selection was verified in the
disposable app's preferences. The original failed CTC warning was not attributed
to the app or its installer.

The app was force-stopped; the disposable emulator and display were stopped.
No earlier emulator or recovery backup was opened. Only this test’s disposable AVD directory was removed; prior AVDs and
backups were left untouched.
