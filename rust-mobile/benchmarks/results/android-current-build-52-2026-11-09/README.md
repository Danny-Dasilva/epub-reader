# Current-source Android APK with retained-symbol guard

The normal-feature ARM64 Rust library was built from the current workspace
using Rust 1.97.1, NDK 27.1.12297006, `--release --locked --offline`, and the
existing isolated on-disk Cargo target `target-android-current48`. The library
was NDK-stripped and packaged as a debug APK with an isolated Gradle source copy.
The temporary APK is
`/tmp/narrator-current52/gradle/app/build/outputs/apk/debug/app-debug.apk`
with SHA-256
`aa6e602a26802ed66f5f65b29bd5defbdba1e4f9d6d02e84ec846cea43f8ca5c`.
The path may be removed by the operating system.

The extracted `libnarrator_android.so` hash was
`fc4e9a0520383285110d2e2855b9349a28aca1780b2b5467e5c57c31eb811e78`,
matching the freshly stripped native library. The APK asset verifier passed
for ONNX Runtime, eSpeak, voice data, and the bundled Arabic font and license.
All 396 selected [source files](source-before.sha256) matched their
[post-build hashes](source-after.sha256), including the generalized
retained-symbol transcript guard. These selected sources do not represent
exhaustive dependency provenance. The isolated Gradle copy matched the
workspace source, excluding generated files and the intentional replacement
of the narrator library. The workspace staged JNI library and APK hashes
matched [before](staged-before.sha256) and [after](staged-after.sha256).
A real 1 GiB temporary allocation succeeded before the isolated Gradle copy.

The first sandboxed Gradle invocation failed before the build because its
local file-lock service could not find a usable wildcard IP. Offline Gradle
packaging succeeded outside that sandbox with the existing local Gradle cache.
No emulator or physical device was accessed. This is build and package
verification only; it does not establish playback, sound quality, alignment
accuracy, timing smoothness or Android performance.
