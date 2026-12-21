# Android EPUB and compatible alignment APK build

Built 2026-11-08 from the local uncommitted workspace using Rust 1.97.1,
Android NDK 27.1.12297006 and an Android API 26 ARM64 linker. Both APKs are
debug signed. The normal artifact uses the optimized release Rust profile; the
benchmark artifact uses the optimized benchmark profile with debug assertions.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-epub-fix.apk` | `15aaf1cfa81ae7b585e93227b6c8b6091c3f17923e343d40a30ba34933952b59` |
| `app-benchmark-epub-fix.apk` | `4b8a76f59db43533d7f4b0262f1fb414423ba7814b6550274de1f618630d28b0` |

Artifacts reside under `apps/android/gradle/app/build/outputs/apk/debug/`.
`apksigner verify` and the staged ONNX Runtime, eSpeak and voice-data verifier
passed on both. Embedded app native libraries match the corresponding Rust
outputs: release `79835091b512eb19b9bf77a72028f579faa5d32740c0adfca12ce9cca61260e5`,
benchmark `e6413acedd0cc33264942d0a1e63654d223d9c8dbd00652c0ea9c7eff3f882ee`.
The staging library and default `app-debug.apk` were restored to the normal
variant. Models are downloaded separately; the APK includes the installer,
not the model weights.

Selected source hashes before compilation and after packaging matched:

| Source | SHA-256 |
| --- | --- |
| Android `Cargo.lock` | `22861761106b64c185f5bcb7f9c2f8e6513cdcbb438a3e4b76caaabf0702a74f` |
| Android `Cargo.toml` | `6e77360d21be38d98c2bb888c2891b24e8745c97bb0da4987ae405134b26819c` |
| Android `src/audio.rs` | `b70cf9730d8fe36a84b8da1de5ed12219f70ed34f0bad07ffa8b8d872bf4a023` |
| Android `src/alignment_policy.rs` | `8a2f934853be2a2a1775f0ce322bfbe28f18c8b14febf7f863451c6276c691b4` |
| Android `app/build.gradle.kts` | `6b0c654f0caa41e5f404da523213f71aecb2ea131d45f3bac0b67de17bcafec1` |
| Android `ModelInstaller.java` | `0ef2416b05aead2171324a064f8b0a321ba2810fb5bf87c95d332b48d1a634db` |
| `reader-epub/src/lib.rs` | `fb552bc8735e897719fe64b45b4d4bb62e9ecba73f211ddd6060b82a633c34ae` |
| `reader-epub/src/speech_cursor.rs` | `f61a40baab50384d5ae5cd0efb2db735deacb652630ac1609b5961417050eebd` |
| `reader-tts/src/leokani.rs` | `2573eea8f12636ee9bf768f167021ed0468530e3e3cf0a4e3689c48e25f4095a` |

The extractor packaging, optional-alignment warning and compatible unsigned
model installer are included. Physical Android startup, audio playback,
word-boundary accuracy and device performance are not established by this build.
The benchmark variant was subsequently exercised in an x86_64 Android
emulator with ARM64 translation; both voices produced PCM and Phonon produced
four structurally valid source/sample ranges. See
`android-emulator-jni-fix/README.md` for the exact setup and limitations.
