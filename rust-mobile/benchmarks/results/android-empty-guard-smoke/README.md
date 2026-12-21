# Empty-output guard: Android emulator synthesis smoke

On 2026-11-08, benchmark APK `app-benchmark-empty-guard.apk`, SHA-256
`6ab1ceea5b2857dc4fcfb53ed0fe5cc9d48091e8d9dd85a8e94d04e37fc5a1d0`, was
installed with `adb install -r --abi arm64-v8a` on the existing isolated Android
15 x86_64 `reader-test` AVD. No app or AVD data was cleared. ARM64 code ran
through native translation; the emulator used host GPU rendering, Xvfb `:92`,
and no audio output.

The companion normal debug APK `app-debug-empty-guard.apk` has SHA-256
`1bc86b9e11eb87fd8c3fbcc86a8f49caf4d1ab16070e893b76076a4ff15ad1ae`.
Both debug-signed APKs passed signature and packaged-asset verification. Only
the benchmark APK was used for the emulator runs.

One native trial per model ran sequentially through `android-device.py`.
[Leokani](leokani.json) imported `e2e/fixtures/sample.epub`, generated 60,000
PCM samples, and reported its first output write attempt. [Phonon](phonon.json)
imported `rust-mobile/benchmarks/fixtures/phonon-alphabetic.epub`, generated
51,840 samples, reported its first output write attempt, and returned four
structurally valid word ranges.

These runs exercise ordinary nonempty synthesis and import, not the empty-output
error path, audible playback, acoustic word accuracy, or physical-device
performance. The empty-output behavior is covered by standalone queue tests.
Emulator timings in the raw records are not device benchmarks.
