# Android sleep sampler build

Built 2026-11-08 from the shared frozen workspace with Rust 1.97.1, Android NDK 27.1.12297006, and the debug APK signing configuration. These are development builds, not store releases.

- Normal APK: `apps/android/gradle/app/build/outputs/apk/debug/app-debug-sleep-final.apk`, SHA-256 `db9f059f123ffac77f26363a1b44b392efeb41393311bb20873c39d069736517`.
- Benchmark APK: `apps/android/gradle/app/build/outputs/apk/debug/app-benchmark-sleep-final.apk`, SHA-256 `d6db80c15b872e4c511638aeb3bc0660eb38d6dd87b38303ead7edf500f0e7b5`.
- Both APKs passed `verify-android-apk.sh` and `apksigner verify`; the packaged narrator libraries matched their respective release and benchmark build outputs byte for byte.
- `cargo test -p reader-audio --offline` passed, including sleep epoch and background poll gate tests. The Java playback job gate test passed. Android ARM64 benchmark feature check and both builds succeeded.

After packaging, workspace formatting changed only the layout of an assertion
inside the `#[cfg(test)]` section of `apps/android/src/sleep_control.rs`; the
APKs predate that test-only formatting, with no runtime change from it.

Position sampling is background work and is fenced by playback epoch. The latest sample used during navigation may lag by the 33 ms polling interval plus scheduling delays, or by the 100 ms fallback tracker interval. Asynchronous output stop can add overshoot. These bounds are not physical device measurements; validate audible transitions and highlight timing on a real Android device.

Timer revisions prevent a queued expiry from pausing after a newer timer is set on the same playback job. Timer setup fails closed and reports an error if the revision bridge fails. Host tests cover stale revisions, concurrent ordering, and failed setup. Changing the timer can briefly wait for a concurrent pending pause; periodic position sampling stays off the UI thread.
