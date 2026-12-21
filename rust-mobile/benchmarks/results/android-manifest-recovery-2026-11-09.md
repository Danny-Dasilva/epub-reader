# Android manifest recovery

The host filesystem filled while a patch attempted to update `apps/android/Cargo.toml`, leaving that untracked file empty. After reclaiming disposable desktop Rust build output, the manifest was reconstructed from a previously captured excerpt and an older local build copy. The original bytes were not recovered, so byte-for-byte identity cannot be established.

Locked, offline Cargo metadata resolved successfully. The restored manifest's default `reader-background-images` feature and prior feature names match the previously retained Cargo fingerprint; the new `benchmark-short-stream` feature was subsequently added for a separate debug-only probe. Default release, `--no-default-features`, and background-image benchmark checks passed after reconstruction. The final manifest also passed default release and short-stream benchmark-profile checks; release correctly rejects the benchmark-only feature. An offline release build completed. These checks establish the exercised configurations, not exact restoration of comments or every possible configuration.

The existing staged production JNI library and APK were not replaced during this recovery. The restored emulator APK, library and settings were checked separately in the [short-stream attempt report](android-short-app-attempt-2026-11-09/README.md).
