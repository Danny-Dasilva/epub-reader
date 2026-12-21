# Android reader-row and crossfade build

These local debug-signed APKs target ARM64 and are not release artifacts. The
normal Rust library uses the release profile; the benchmark library uses the
optimized benchmark profile with debug assertions and instrumentation. Rust
1.97.1, Android NDK 27.1.12297006 and the API 26 linker were used.

| Artifact | APK SHA-256 | Embedded narrator native library SHA-256 |
| --- | --- | --- |
| `app-debug-reader-rows.apk` | `bf3b81fd5797a77ede2e8a8c05216579b6beed8d6ba23f3fe81060172d0a5f4c` | `e6faea303bf9422d0aadf493d0c882e4b15754a9209b1b2a1c340aa2afb52605` |
| `app-benchmark-reader-rows.apk` | `cabb236bab617ce3de23a50aaef2d714c08f1d8c3d3d33ca77d24606961c5217` | `517cafc9ccad8b4a5faf531fc59f60b16db9815a7ee5944ddab7f0416d18c2b7` |

Both APK signatures verified. The embedded native libraries matched their
respective Rust outputs. `scripts/verify-android-apk.sh` verified the staged
ONNX Runtime, eSpeak and voice-data assets plus bundled Arabic font and its
license. Normal JNI and `app-debug.apk` staging were restored.

Selected post-build source SHA-256 values: Android `src/lib.rs`
`cadac915c70f01192adafcb988221fa8b653bb682ef8d97db3daa01a8533f913`,
`src/reading_layout.rs` `98708790a93af6beb97accf1438bc9ba16bba0dfdd85eece879d4ce28b4f6f31`,
`src/highlight_transition.rs` `2abecf1645bbb516f6d70c86be21a89d5c3bcf2f01001857edacca6940bb59fd`,
`src/audio.rs` `94877db77d5df53cf11194f4908fc732de229056c30ebe683bc34b18d1029970`,
and `reader-epub/src/speech_cursor.rs` `00ec0ae69c00ac852de4daf0885d6a6fe89e7a419f3b54b59e243ba904533203`.
This uncommitted workspace was not independently frozen or attested as a whole.

The reader-row tests cover images before, between and after a confirmed
duplicate heading, Unicode formatting and byte offsets, stored-index scroll
redirection, ambiguous prose, and an actual mixed-direction EPUB fixture.
Host GPUI/Cosmic tests cover the two-word crossfade's paint, layout reuse,
reduced-motion and recycled-row expiry; they do not measure Android frame
time, acoustic accuracy or subjective smoothness. The Leokani partial mapping
retains structurally valid source groups and warns when groups are omitted;
it does not establish acoustic timing accuracy. Emulator results, if completed,
are documented separately with the tested APK hash.
