# Isolated Android build with numeric-colon provenance

The current normal-feature Android ARM64 library was built offline with Rust
1.97.1 and Android NDK 27.1.12297006, stripped, and packaged in a separate
Gradle debug project. The APK is temporarily available at
`/tmp/narrator-numeric46-build/gradle/app/build/outputs/apk/debug/app-debug.apk`
with SHA-256
`3740870f1af56e53b2f55999ccc4e8e444c6162e034e6d5346f7b847f15b7b21`.
The packaged `libnarrator_android.so` hash
`5f1c30ee54d539745bf73f5daa7071691d0f5e04d9a0eb886c76f8601b329eee`
matched the newly built stripped output. The APK asset verifier passed.

The [396 selected Rust, Cargo, Java and Android configuration files](source-before.sha256)
matched before and after packaging. The copied Java tree also matched. These
checks are not exhaustive dependency provenance. The workspace's staged APK
and native library remained unchanged at SHA-256
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d` and
`d5faf045a0b36832ccf945c2a1eae8cd37122d772fd970001f2a77b7f03a8afd`.

The APK has not been installed or run for this build; the temporary path may
not persist. Build verification does not establish physical-device audio,
word-boundary accuracy, performance or sound quality.
