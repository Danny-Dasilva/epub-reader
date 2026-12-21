# Android leading-image build

These local debug-signed APKs target ARM64 and are not release artifacts. The
normal Rust library uses the release profile; the benchmark library uses the
optimized benchmark profile with debug assertions and instrumentation. Rust
1.97.1, Android NDK 27.1.12297006 and the API 26 linker were used.

| Artifact | APK SHA-256 | Embedded narrator native library SHA-256 |
| --- | --- | --- |
| `app-debug-leading-images.apk` | `12bfa0edb1a3b4173b402b3d36109e20a86dd710ce6bcc485934c81636982f63` | `3574498016a44e09ef79f89c471664633b731fb6724bda901f7def7dff2a2a24` |
| `app-benchmark-leading-images.apk` | `6c9537f1ee60717c060b8f236091a65b0cce6d62bab2e1c1f5874bd3c82eb152` | `bcd95793c2de5e6d94ac21a6f820991e6c04fe756e637a02acc2c6e64f8d0e8f` |

The embedded native libraries matched their respective Rust outputs.
`scripts/verify-android-apk.sh` verified staged ONNX Runtime, eSpeak and
voice-data assets plus the Arabic font and license. Normal JNI and
`app-debug.apk` staging were restored. Emulator testing, when completed, is
recorded separately against the exact benchmark APK hash.

Selected post-build source SHA-256 values: Android `src/lib.rs`
`731226760200ff9d3e9662e39abcd3170614a54a67334dc9dd0c328287b2d654`,
`src/reading_layout.rs` `b4da0f38e8b5dcbb64326c620a9810a2fcf731a1423d89f4bf51046da52c857e`,
`src/highlight_transition.rs` `2abecf1645bbb516f6d70c86be21a89d5c3bcf2f01001857edacca6940bb59fd`,
`src/audio.rs` `94877db77d5df53cf11194f4908fc732de229056c30ebe683bc34b18d1029970`,
and `reader-epub/src/speech_cursor.rs` `00ec0ae69c00ac852de4daf0885d6a6fe89e7a419f3b54b59e243ba904533203`.
This uncommitted workspace was not independently frozen or attested as a whole.

The reader-row tests cover images before, between and after a confirmed
duplicate heading, initial scrolling to row zero so leading images remain
visible, Unicode formatting and byte offsets, stored-index scroll redirection,
ambiguous prose, and a mixed-direction EPUB fixture. Host GPUI/Cosmic tests
cover crossfade paint, layout reuse, reduced motion and recycled-row expiry.
These checks do not measure physical-device frame time, acoustic accuracy,
sentence transitions or subjective smoothness. Leokani partial mapping keeps
structurally valid source groups and warns when groups are omitted; it does not
establish acoustic timing accuracy.
