# Isolated Android normal-feature build

The current normal-feature Android Rust library was built offline with Rust
1.97.1, NDK 27.1.12297006, `--release --target aarch64-linux-android`,
and two build jobs. The freshly built library was copied to a separate Gradle
project, stripped with the NDK `llvm-strip --strip-unneeded`, and packaged
using offline Gradle `assembleDebug`. Its SHA-256 is
`6b34f131a8490b729111900a2a9d905eeade1d178456f3b41575235d9e2a99f9`;
the exact library bytes were verified in the APK.

The candidate APK is
`/tmp/narrator-current40/gradle/app/build/outputs/apk/debug/app-debug.apk`,
SHA-256 `d3c18c7a63136f58378f9c0d8361ad6696689a26944150d57120aaa9aded5812`.
`verify-android-apk.sh` passed for packaged eSpeak and ONNX Runtime libraries,
voice data, and Arabic font and notice. A [manifest of 395 selected source
files](source-sha256.txt)—Rust, Cargo, Java, Kotlin Gradle and XML files under
the Android app and shared crates, excluding generated build/target trees—was
identical before and after compilation and packaging. It is not an exhaustive
dependency or build-environment provenance record.

The existing workspace APK remained SHA-256
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d` and its
staged narrator JNI library remained
`d5faf045a0b36832ccf945c2a1eae8cd37122d772fd970001f2a77b7f03a8afd`.
No emulator or physical device was used, and the new candidate was not
installed or run. The `/tmp` APK may not persist. Asset checks and compilation
do not establish audible sound, word-boundary accuracy, runtime behavior, or
mobile performance.
