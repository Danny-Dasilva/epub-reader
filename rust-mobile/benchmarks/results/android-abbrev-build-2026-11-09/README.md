# Isolated Android build with embedded abbreviation handling

A fresh, normal-feature ARM64 Rust release build was made offline with Rust
1.97.1 and Android NDK 27.1.12297006, using a new isolated Cargo target and a
copied Gradle project. The debug-signed APK is at
`/tmp/narrator-abbrev47/gradle/app/build/outputs/apk/debug/app-debug.apk`
(SHA-256 `50f083c8cbdd3e2b27b94f15eefdc9d2ecedb5c0ea4edceb0a9c801e393a64d0`).
The packaged stripped narrator library matches the fresh build's staged bytes
(SHA-256 `04567308fded58f6ee4ad18b455fb117844fcdcc726fcb34c31898c7bc61c60b`).

The APK passed `apksigner verify` and `scripts/verify-android-apk.sh`, which
checks staged ONNX Runtime, eSpeak, voice data, the embedded Arabic font and
license. The local Gradle dependency cache was reused offline; it was not
independently audited. Gradle required access to local network interfaces for
its file-lock service. The 396 selected source files in
[source-before.sha256](source-before.sha256) matched
[source-after.sha256](source-after.sha256); this is not exhaustive dependency
provenance and does not capture potential additions to the source tree.

The workspace's staged APK and JNI library matched their pre-build SHA-256
values. The candidate has not been installed or run. This build and asset
verification do not establish Android performance, audible quality, or word
alignment. The temporary APK path may not persist.
