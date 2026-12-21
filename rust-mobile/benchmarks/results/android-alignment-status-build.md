# Android alignment and playback-status build

Built 2026-11-08 from the local uncommitted workspace with Rust 1.97.1, Android
NDK 27.1.12297006 and the API 26 ARM64 linker. Both APKs are debug-signed. The
normal APK uses Rust's optimized release profile; the benchmark APK uses the
optimized benchmark profile with debug assertions and benchmark instrumentation.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-alignment-status.apk` | `d1ad5f53d00bbe7b18b114d264eee6c1f88e87d32e8326fdb47f6f137f1c3332` |
| `app-benchmark-alignment-status.apk` | `39c3eb84e3e90630ae9987f9acf746f0bc3a09ff05a880b517cd8875ff8962d6` |

Artifacts are in `apps/android/gradle/app/build/outputs/apk/debug/`. Both pass
`apksigner verify` and `scripts/verify-android-apk.sh`. The extracted ARM64
native library hashes match the respective Rust build outputs:
`1575f6405ebfd120675ca75aab9fdc22a6fa9191f8f0c6a38827b8bd2f73930d` normal
and `f91ca65e7c9957feab1726e0c0634863f94a91ced0d1312a8ec782c3d3de4bea`
benchmark. Normal JNI staging and `app-debug.apk` were restored after packaging.

Selected post-build source hashes, not an independently frozen source snapshot:

| Source | SHA-256 |
| --- | --- |
| Android `Cargo.lock` | `22861761106b64c185f5bcb7f9c2f8e6513cdcbb438a3e4b76caaabf0702a74f` |
| Android `Cargo.toml` | `6e77360d21be38d98c2bb888c2891b24e8745c97bb0da4987ae405134b26819c` |
| Android `src/lib.rs` | `f46d0f0cd1ba1c5d2b6de4c2fae5e65a43de319d1c5bfcdbe7e202c656e4d224` |
| Android `src/playback_status.rs` | `188af82fe59adbe0234f70458ea4aaf8ff85ffb20a22318980fef5ab969e11a1` |
| `reader-tts/src/transcript.rs` | `651976e1297192a1288e03e5054b444365138135660a37402f93839d710fac56` |
| `reader-align/src/lib.rs` | `14653d8c6d95ff4cc15a60bf5164e227ea6b4a17aeba750bf4ec6c1f9e31281a` |

Playback-status and sentence-navigation standalone tests pass. This build
includes source-range and alignment-integrity changes. It has not yet been
launched on a physical device; packaging does not prove audible quality,
acoustic boundary accuracy, or Android performance. The previous emulator UI
navigation test used the prior APK as recorded in
`android-navigation-background-2026-11-08.md`.
