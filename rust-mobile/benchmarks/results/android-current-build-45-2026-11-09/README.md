# Isolated Android build with grouped-number provenance

The normal-feature Android ARM64 Rust library was compiled from the current
workspace offline with Rust 1.97.1 and Android NDK 27.1.12297006, stripped,
and packaged using an isolated Gradle project. The candidate debug APK at
`/tmp/narrator-current45/gradle/app/build/outputs/apk/debug/app-debug.apk` has
SHA-256 `c70442ff2ca50507c4ebf9b233fad234d8f09d0e4cd7d86b67b9032b38986b0f`.
Its extracted `libnarrator_android.so` has SHA-256
`3e8cfe87aa60fc44d9bf78c30a9cfe68a8f0116644e27cb80a89f8b118782a21`, matching
the freshly built, stripped library. `verify-android-apk.sh` passed for the
packaged ONNX Runtime, eSpeak, voice data and Arabic font/license assets.

The 396 selected Rust, Cargo, Android Java, and Android configuration files in
[source-before.sha256](source-before.sha256) matched [after packaging](source-after.sha256).
This is not exhaustive dependency or binary provenance. The workspace's staged
APK remained SHA-256 `5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`
and its staged JNI library remained
`d5faf045a0b36832ccf945c2a1eae8cd37122d772fd970001f2a77b7f03a8afd`.

The candidate APK has not been installed or run. Its temporary path may not
persist. This build does not establish real-device playback, audible quality,
word-boundary accuracy, or runtime performance.
