# Android crossfade and partial Leokani mapping build

These are local debug-signed APKs. They are not release artifacts and have not
been validated on a physical device. The normal Rust library uses the release
profile; the benchmark library uses the optimized benchmark profile with debug
assertions and instrumentation. Both target ARM64 and use Rust 1.97.1 and NDK
27.1.12297006.

| Artifact | APK SHA-256 | Embedded narrator library SHA-256 |
| --- | --- | --- |
| `app-debug-crossfade-partial.apk` | `8a5a62141664b816c104774e5830b33c0b5418f48239ea200554b34b4fcaced8` | `5a9a04d346225a7d30ebf20eaba86ee273b0fb421d7966cf00525381874b1494` |
| `app-benchmark-crossfade-partial.apk` | `ef43cd0fa61d2170ec02cf9a31655ce92553db6ce6d2c6142d96f26ba942714e` | `464f68f7aa3a8749bd5f81da0459fe84bcadfaa25d64a4359383d1898761313f` |

Both APK signatures verified using v2 signing. The embedded narrator libraries
matched their respective Rust build outputs. `scripts/verify-android-apk.sh`
verified packaged ONNX Runtime, eSpeak, voice-data assets, bundled Arabic font
and font license. Normal JNI and `app-debug.apk` staging were restored.

For source orientation, post-build SHA-256 values were: Android `src/lib.rs`
`ba8d0a2220a490f7f029e169dc4b734a9a9acccfc88ff53e0f963d3cddc06759`,
`src/audio.rs` `94877db77d5df53cf11194f4908fc732de229056c30ebe683bc34b18d1029970`,
`src/highlight_transition.rs` `2abecf1645bbb516f6d70c86be21a89d5c3bcf2f01001857edacca6940bb59fd`,
vendored GPUI `line_layout.rs` `ce44eb79f3fb14fff3f6b75cca7f4ad17721bae3d6f151146c850ebdfb14d512`,
vendored WGPU `cosmic_text_system.rs` `6e312a5ba31fa36008bf34c335cdf771aeeac7c78dd85e9ad409d5860b0a80e6`,
and `reader-tts/src/leokani.rs` `a0716510451b8515795a89f87572ddda09e918d85b85af341972fab587523c5c`.
The workspace is uncommitted and these selected hashes do not independently
prove a complete source snapshot.

Host checks covered Leokani mapping, two-word GPUI/Cosmic paint and shaping
cache reuse, reduced motion, chapter changes, gap carry, and a recycled-row
animation restart. Outgoing marks are bounded by a reader-owned monotonic
deadline, and the current mark remains visually stronger. These checks do not
measure Android frame cost, speaker timing, subjective smoothness, or the
acoustic accuracy of either model's word boundaries.
