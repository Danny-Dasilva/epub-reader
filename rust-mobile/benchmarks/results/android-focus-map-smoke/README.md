# Android focus and mapping build: emulator synthesis smoke

On 2026-11-08, the benchmark APK `app-benchmark-focus-map.apk` (SHA-256
`9a32896aa1b86f16722dc4972a865a855042025b6e1cc9a9454d5e0d86cce1a7`)
was installed with `adb install -r --abi arm64-v8a` on the existing isolated
Android 15 x86_64 `reader-test` AVD. The app package was not present before
installation; model assets remained available in the AVD's storage. No app data
or AVD data was cleared. ARM64 code ran through native translation.

The companion normal debug APK is `app-debug-focus-map.apk` (SHA-256
`9575bc6889a632f2dca114d5e64a3e3e2993790995bb06cc289eea6ad3051558`).
Both APKs passed signature verification and the repository's packaged asset
checks. The normal APK was built from the same workspace, but was not the APK
used for the emulator synthesis checks below. These are debug-signed builds.

The emulator was launched with `-port 5580 -no-window -no-audio -no-snapshot
-no-boot-anim -gpu host`, `ANDROID_AVD_HOME=/tmp/narrator-desktop5-emulator/avd`,
`ADB_SERVER_PORT=5048`, and `DISPLAY=:91` provided by Xvfb. Its host Vulkan
renderer selected an NVIDIA GeForce RTX 5090. The previous SwiftShader launch
crashed the emulator process with `Invalid source language operand: 10`; host
rendering kept the same newly built APK running. This isolates a useful
renderer workaround, not the root cause of the SwiftShader failure.

With `ADB_SERVER_PORT=5048`, the repository's `android-device.py` ran one
native trial per model sequentially: Leokani with `e2e/fixtures/sample.epub`
and Phonon with `rust-mobile/benchmarks/fixtures/phonon-alphabetic.epub`.
The raw results are [leokani.json](leokani.json) and [phonon.json](phonon.json).
Both completed import and synthesis. Leokani produced 60,000 PCM samples;
Phonon produced 51,840 and four structurally valid word ranges.

This does not exercise the delayed audio-focus callback race and does not
measure real-device performance, audible output, sentence transitions, or
acoustic highlighting accuracy. The host model regressions test the callback
gate separately.
