# Android mixed-bidi candidate build

**Interim snapshot:** Subsequent rapid-navigation testing identified a
cancellation-wait issue, so these APKs predate the follow-up audio fix. They
are retained for reproducibility and should not be mistaken for the latest
build after that fix.

Built 2026-11-08 with Rust 1.97.1, Android NDK 27.1.12297006 and the ARM64
API 26 linker. The normal library uses the release profile; the benchmark
library uses the optimized `benchmark` profile with debug assertions and
benchmark-only instrumentation. Both APKs are debug-signed pre-alpha builds.

| Artifact | SHA-256 | Embedded narrator library SHA-256 |
| --- | --- | --- |
| `app-debug-bidi-candidate.apk` | `09159ce6197570da519b667e669a8627c12f04d2f8914a0ebde011f11dbd85f8` | `519e9cb1572eda143bed20a4878c74decfe8136b6b1b16e7111bfb2dd76ce937` |
| `app-benchmark-bidi-candidate.apk` | `34f579601b3a2f7b2681eeffc2522f19e9e964366d9c94181cd3903a94c43d6a` | `17768241463dfc50a44b1dbbcc884938ed1053ad70a88c788de5cf53f8c9a24a` |

Both signatures, embedded narrator library hashes, ONNX Runtime, eSpeak and
voice-data assets, Arabic font and its OFL notice passed verification. The
packaged GPUI Apache-2.0 notice matches the vendored license. Normal library
and `app-debug.apk` staging were restored after packaging. No claim is made
that these are physical-device performance or acoustic measurements.

Selected source hashes after the build:

- Android `Cargo.toml`: `13a375eec9464f838880e1d3633bf461d76e45ddddc4ad26678ff8b8a803e09c`
- Android `Cargo.lock`: `75e33dc0d7bc7655519ea578824105ed61b7a98e82a089ef813e35a3d252d9b8`
- Vendored GPUI `line.rs`: `8009676e8e5b80f06408bd5fb51c80ae544450a47f60d39777adf99698d50e64`
- Vendored GPUI `line_layout.rs`: `17010c49932661efa8d5dadd4a7e9af8ded3f4740ec053ad49e63e3a8ab35178`
- Vendored WGPU `cosmic_text_system.rs`: `6e312a5ba31fa36008bf34c335cdf771aeeac7c78dd85e9ad409d5860b0a80e6`
- Android `NarratorAudio.java`: `3dbe098e0ee4b47f9570eea4e9b79c40010f669404de6c88105a60647e472e6c`
- Android `PresentedFrameClock.java`: `1d15f516fbb74b7a168429cc32eb607c5ed5eb6b952b195507001353d43e35ae`

The workspace was not independently committed/frozen; these hashes do not
establish provenance for every source or dependency file. The real-Cosmic
host regression tests and remaining candidate limitations are in
`../../prototypes/highlight/rtl-experiment/README.md` and
`../../apps/android/vendor/gpui-pre/ANDROID-RTL.md`.
