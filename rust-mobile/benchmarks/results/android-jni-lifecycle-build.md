# Android JNI, lifecycle and timing APK build

Built 2026-11-08 from the local uncommitted workspace using Rust 1.97.1,
Android NDK 27.1.12297006 and an Android API 26 ARM64 linker. Both APKs use
Gradle's debug signing and are not production releases. The normal APK contains
the optimized Rust release profile; the benchmark APK contains the optimized
`benchmark` profile with benchmark hooks and debug assertions enabled.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-jni-lifecycle.apk` | `02f849c94d9efb5c440e201f81854d17c451fc78600d131642ee2b2dab58546b` |
| `app-benchmark-jni-lifecycle.apk` | `9d7a4cc6e37137d3d6f840a3f962069c0116eeca2d15b1e0c8b72d4e3c00408e` |

They reside in `apps/android/gradle/app/build/outputs/apk/debug/`. Both
signatures passed `apksigner verify`. The asset verifier confirmed the staged
ONNX Runtime, eSpeak and voice data. The embedded `libnarrator_android.so`
matched the corresponding Rust build: release SHA-256
`f852a725eb01956dde31c0aca85753bb0cae51c22b9ba14757780e1a623d3bba`;
benchmark `4847c0a299f477bd1b12bbbfae3bb400024d1565c99389e2a5af6446c81bd4b3`.
The staged JNI library and default `app-debug.apk` were restored to the normal
variant after packaging.

Source hashes before compilation and after packaging matched:

| Source | SHA-256 |
| --- | --- |
| Android `Cargo.lock` | `22861761106b64c185f5bcb7f9c2f8e6513cdcbb438a3e4b76caaabf0702a74f` |
| Android `Cargo.toml` | `6e77360d21be38d98c2bb888c2891b24e8745c97bb0da4987ae405134b26819c` |
| `src/audio.rs` | `2d01c294e0d66cb5ef0f2722a3c88e5c567feb8a54be8d66339a47a1b398367e` |
| `src/lib.rs` | `0168303d3a81ff2d7a24dbcbf1dc73370c48e9f8833ff302339874bfef671594` |
| `src/job_claim.rs` | `ed8b6cb5a7351fa0b033dcca18d978ebb9e0e0022af253003b23f245e9caac73` |
| `NarratorPlaybackService.java` | `8ff612a44ce07ca3838ae22c25426d66c99e492d09b7957c3807813648862746` |
| `PlaybackJobGate.java` | `4820dd85843f1f2260dd5d6ff7c55b39e4234dccac81695edf40c05b7706ea27` |
| `reader-tts/src/leokani.rs` | `2573eea8f12636ee9bf768f167021ed0468530e3e3cf0a4e3689c48e25f4095a` |
| vendored `jni-0.22.4/src/env.rs` | `617990524348ffe64b4ce21ef61856fdb89c98acc110d61c9214a7a1033e0061` |

The JNI change is narrowly scoped to Android ARM64; its provenance and license
are in `apps/android/vendor/jni-0.22.4/NARRATOR-PATCH.md`. The standalone job
claim and lifecycle-ordering tests, ARM64 check and Java compilation passed.
This document records build verification only: physical-device startup,
audio quality, timing accuracy, and performance remain unverified.
