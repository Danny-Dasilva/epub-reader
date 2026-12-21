# Android sentence navigation build

Built 2026-11-08 from the local uncommitted workspace using Rust 1.97.1,
NDK 27.1.12297006 and the Android API 26 ARM64 linker. Both APKs are debug
signed. Normal uses the optimized Rust release profile; benchmark uses the
optimized benchmark profile with debug assertions and benchmark features.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-sentence-navigation.apk` | `955da9095e62a1d3d5107ce4c01d3e347a59d89906f98878063c5a204613d166` |
| `app-benchmark-sentence-navigation.apk` | `e12daa2e56e546e66a915db1e7cf2b5f1e518b6ae212881e358b3450b20671ff` |

Artifacts reside under `apps/android/gradle/app/build/outputs/apk/debug/`.
Both pass `apksigner verify` and `scripts/verify-android-apk.sh`. Native library
hashes extracted from the normal and benchmark APK respectively match their
Rust outputs: `c390bca0b9b6af25e64899aa90f501073aa04caf1ed2ff8344ec1cf99bda3e6a`
and `21eb6d0b7de9ebc0eb8964b85ad28c6900208c7b0c4f6f5c40ad0b875174cf10`.
The default app-debug APK and staged JNI library were restored to normal.

Selected post-build source hashes (not an independently frozen source snapshot):

| Source | SHA-256 |
| --- | --- |
| Android `Cargo.lock` | `22861761106b64c185f5bcb7f9c2f8e6513cdcbb438a3e4b76caaabf0702a74f` |
| Android `Cargo.toml` | `6e77360d21be38d98c2bb888c2891b24e8745c97bb0da4987ae405134b26819c` |
| Android `src/lib.rs` | `420bacf438dca038e0d0b670aec8da40b8283ab85c38f4792a886a4ed2b32f59` |
| Android `src/sentence_navigation.rs` | `ef269c37df8f72bf1a700187a547b73d04160fb64ef579c9b5bfbe71693cd350` |
| `reader-epub/src/lib.rs` | `f009338f027a6fb0cffc9289d259965feb6db140a8d05a79b56de847e04ac5c1` |
| `reader-align/src/lib.rs` | `ea2eb934309da9525cc8468b21ea9b5ec8927ff132701e2c68a83de3d222813d` |

The sentence-navigation helper has four standalone host tests and Android ARM64
benchmark-feature compilation passed. These APKs have not been run on a
physical Android device; this build does not establish audio or timing quality.
