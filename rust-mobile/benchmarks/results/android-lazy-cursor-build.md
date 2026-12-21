# Android lazy-cursor APK rebuild

Built 2026-11-08 from the current local working tree, which contains uncommitted
changes. These are debug-signed APKs; the normal variant embeds Rust release
code without benchmark instrumentation, while the benchmark variant embeds
Rust `benchmark` profile code with its `benchmark` feature and debug
assertions. Both use Gradle `assembleDebug`; neither is a production release.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-lazy-cursor.apk` | `52d8997586edb403713bffa1c2238cfc346190d8fb280fee3ae441b54bfe8479` |
| `app-benchmark-lazy-cursor.apk` | `42bd0c35ce8887b14f329c3198792b2e29a40cd98c8dc785650511df88894bbf` |

Both are under `rust-mobile/apps/android/gradle/app/build/outputs/apk/debug/`.
Rust 1.97.1 (`8bab26f4f 2026-07-14`), Android NDK 27.1.12297006, target
`aarch64-linux-android` (API 26 linker), offline Cargo and Gradle were used.
Gradle reported compile/target SDK 36 and minimum SDK 26.

The Android `Cargo.lock` was **re-resolved offline** after a temporary JNI
investigation, rather than restored from the prior untracked lock; its SHA-256
is `4871e03302d25f393ba0c2f9b458df99c1b2c4572e13909f6d6de82e22875c7d`.
Therefore these are a fresh dependency resolution and are not claimed to
reproduce earlier APKs. Resolved versions include registry `jni 0.22.4`
(checksum `5efd9a482cf3a427f00d6b35f14332adc7902ce91efb778580e180ff90fa3498`),
registry `android-activity 0.6.1` (checksum
`0f2a1bb052857d5dd49572219344a7332b31b76405648eabac5bc68978251bcd`),
registry `gpui-pre 0.3.6` (checksum
`a0437c0b83e636a92bd1a39fa1d05fb632ae671289537497b35871ffbe231b84`),
`gpui-kit` Git revision `13c716b687b47f96a677aaf46c8fa341fa7208da`, and
`gpui-mobile` Git revision `5fd54f4554263ae06753e90472c7f2e2ff5d7495`.
Neither Cargo manifest nor lock includes the temporary JNI diagnostic paths.

Relevant source SHA-256 values at build time:

- Android `src/lib.rs`: `f0af4b33a35ca5e0ee99a3272dc04a98ae63b1b1770a3348435e7c6b4c9b3f6d`
- Android `src/audio.rs`: `f6484e95783758041476804767f883077b7b8a9871af34030b769586c3b8b45d`
- Android `src/pcm_queue.rs`: `a1c5d622874ebf116d5d5654ea194cf5e6ee35983a2f8f1bbdb699c8380b00c6`
- EPUB `src/speech_cursor.rs`: `d98ae058de027978a7028f890b74b5428d953ceb7683fb0c317f91a0fb52d1c7`
- `NarratorAudio.java`: `8e698fb1f9541f37c919d0671eea0f9ef78a72c4598730f5cb61e4de35adf963`
- `PcmWriteLoop.java`: `31ffa2c34b3d4d408737431b9e729017bcd6e231f979e67f82b67f6e67184b28`

Validation: Android benchmark-feature `cargo check`, normal Rust `--release`
build and `--profile benchmark --features benchmark --locked` build all passed.
Gradle packaging and `apksigner verify` passed for both APKs. Extracted
`libnarrator_android.so` matched each corresponding built .so byte for byte.
`verify-android-apk.sh` validated the staged manifest and exact packaged ONNX
Runtime, eSpeak native library and eSpeak voice-data assets for both APKs.
Neither APK has been launched on a physical device. The emulator startup issue
is documented separately in `android-emulator-startup.md`.
