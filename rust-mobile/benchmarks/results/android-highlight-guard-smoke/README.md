# Highlight completion guard: Android emulator synthesis smoke

On 2026-11-08, benchmark APK `app-benchmark-highlight-guard.apk` (SHA-256
`e3922d617ee9a248b62b304d7a11ab0fe5e5b385a24f629445afb28805559a58`) was
installed over the prior debug APK with `adb install -r --abi arm64-v8a` on
the same isolated Android 15 x86_64 AVD described in the
[previous smoke](../android-focus-map-smoke/README.md). The emulator used ARM64
native translation, the host renderer, Xvfb and no audio output. No app or AVD
data was cleared.

The companion normal debug APK `app-debug-highlight-guard.apk` has SHA-256
`b42e8be853bfc7b7c28b64ef2ed50ac56fec3bd9ddb63d76bfa845daa5ad7d59`.
Both debug-signed APKs passed signature verification and the packaged asset
checks. The normal APK was not the APK used for the smoke tests.

One native trial per model ran sequentially through `android-device.py`:
[Leokani](leokani.json) imported `e2e/fixtures/sample.epub` and generated
60,000 PCM samples; [Phonon](phonon.json) imported
`rust-mobile/benchmarks/fixtures/phonon-alphabetic.epub`, generated 51,840
PCM samples and returned four structurally valid word ranges.

These checks establish successful import and synthesis for this build. They do
not directly exercise the highlight-completion race or validate audible output,
sentence transitions, acoustic highlight accuracy, or phone performance.
