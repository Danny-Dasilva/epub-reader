# Android playback sampler: emulator smoke

On 2026-11-08, the debug-instrumented `app-benchmark-poll-guard.apk`, SHA-256
`3614e8286484c02ebedff18a26f3c784e1cf80a3147966022980384f68f25ae0`, was
installed with `adb install -r --abi arm64-v8a` on the existing isolated
Android 15 x86-64 emulator, using ARM64 native translation, host GPU rendering
and no audio output. No app or emulator data was cleared. The companion normal
debug APK `app-debug-sampler-guard.apk` had SHA-256
`ae21224c15f8c72b1ea8d9ce7f3407f876917c4883d5a41d76037d4b4c8fef79`;
only the instrumented APK was used for these checks.

One native trial each completed for [Leokani](leokani.json) using
`e2e/fixtures/sample.epub` (60,000 PCM frames) and [Phonon](phonon.json)
using `benchmarks/fixtures/phonon-alphabetic.epub` (51,840 frames and four
structurally valid display ranges). Each trial reported its first output-write
attempt. During continuing Phonon playback, screenshots captured one second
apart show the reader in `Playing.` state with [It](screen-1.png) and then
[tests](screen-3.png) highlighted. The remaining screenshots are retained in
this directory. The screen observations do not establish the exact word/audio
synchronization or animation smoothness.

The screenshots and normal synthesis checks did not induce a bridge failure.
The distinction between a failed position/pause sample and actual frame zero
or resume is covered by standalone host tests in `position_sample.rs`; the
Android ARM64 benchmark-feature build passed compilation. Raw emulator timing
does not measure physical-phone performance, audible output, or acoustic
word-boundary accuracy.

Post-run source hashes: `position_sample.rs`
`50ce2d21000ecc3878f6989275dec59beed8de81582b91432fbbe7aa0fb0274c`,
`audio.rs` `682f377b73f6b575a97d904f42b5fcde62ad3a14bc9c5628d7505c550bea563b`,
and `lib.rs` `392f49c6f7b47b80a5842e90fb1b96f39c1af47d38c6ede4dcc31117ea2f0c66`.
These are post-run snapshots, not by themselves proof of compiled source.
