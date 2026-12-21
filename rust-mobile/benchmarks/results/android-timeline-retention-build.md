# Android timeline-retention APK rebuild

Built 2026-11-08 from the local uncommitted working tree. The debug-signed
normal APK uses optimized Rust release code; the benchmark APK uses the
optimized `benchmark` profile, the `benchmark` feature and debug assertions.
Both were packaged with Gradle `assembleDebug`; neither is a production release.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-timeline-retention.apk` | `131b51a75ab53da4b969e7008f268912e0982548e58e5e65a8ce4036b0cd6ccb` |
| `app-benchmark-timeline-retention.apk` | `5d08a3535ce2727cd0e11ffe8bf1120756eb6e1fcfdaab70dcb77d94e64c849d` |

Artifacts are under `rust-mobile/apps/android/gradle/app/build/outputs/apk/debug/`.
Rust 1.97.1, Android NDK 27.1.12297006, target `aarch64-linux-android` with API
26 linker, offline `--locked` Cargo and offline Gradle were used. The lockfile
SHA-256 is `4871e03302d25f393ba0c2f9b458df99c1b2c4572e13909f6d6de82e22875c7d`;
see `android-lazy-cursor-build.md` for dependency versions and the earlier
lockfile re-resolution caveat. No diagnostic patches were used.

Source hashes captured immediately after the native builds:

- `apps/android/src/lib.rs`: `f0af4b33a35ca5e0ee99a3272dc04a98ae63b1b1770a3348435e7c6b4c9b3f6d`
- `apps/android/src/audio.rs`: `47942ba6f552d347cf37553a9efe386fd06132e12c5c2c807451bf19edda5e0c`
- `apps/android/src/pcm_queue.rs`: `a1c5d622874ebf116d5d5654ea194cf5e6ee35983a2f8f1bbdb699c8380b00c6`
- `apps/android/src/timeline_prune.rs`: `f816e2fbff1318690629b728a371219de7ecc4c48fbe8253882ff1d19e4c2a29`
- `crates/reader-epub/src/speech_cursor.rs`: `d98ae058de027978a7028f890b74b5428d953ceb7683fb0c317f91a0fb52d1c7`

ARM64 benchmark-feature check, both optimized Rust builds, Gradle packaging and
`apksigner verify` passed. The packaged native libraries match their respective
build outputs byte for byte, and the asset verifier checked the staged
checksums and packaged ONNX Runtime, eSpeak library and voice-data assets.
The model agent separately ran the timeline-retention host tests. Neither APK
was installed or tested on a physical device during this rebuild.
