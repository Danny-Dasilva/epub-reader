# Android lookahead and highlight APK rebuild

Built 2026-11-08 from the local uncommitted working tree. Both APKs are debug
signed and are not production releases. The normal APK contains the optimized
Rust release profile. The benchmark APK contains the optimized `benchmark`
profile with the benchmark feature and debug assertions enabled.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-lookahead-highlight.apk` | `40e0bcf88f15185bd61336c7aad312bbf56c95dc3172f20ed250bca671c161f2` |
| `app-benchmark-lookahead-highlight.apk` | `d4391dc63b0831c6b4e15d3168b179eb3cf5aeaa0b6010d46a543a868375c1b3` |

Artifacts are under `apps/android/gradle/app/build/outputs/apk/debug/`. Rust
1.97.1, Android NDK 27.1.12297006, the `aarch64-linux-android` target with API
26 linker, offline locked Cargo, and offline Gradle `assembleDebug` were used.
Gradle required access to local sockets outside the filesystem sandbox. The
Android lockfile SHA-256 is
`4871e03302d25f393ba0c2f9b458df99c1b2c4572e13909f6d6de82e22875c7d`;
see `android-lazy-cursor-build.md` for the earlier lockfile re-resolution
caveat. Temporary JNI diagnostic patches were not used.

Source hashes before the Rust builds, which matched after packaging:

- `apps/android/src/lib.rs`: `0168303d3a81ff2d7a24dbcbf1dc73370c48e9f8833ff302339874bfef671594`
- `apps/android/src/audio.rs`: `277e69741fe0f50b39ea8048ae64a2fb0374e403d3f5742a69def93ab1dd9307`
- `apps/android/src/pcm_queue.rs`: `001d9f99cea3341a3d50417205e4fc35bfa67f96ecb711cd4960d8b948b715b9`
- `apps/android/src/timeline_prune.rs`: `f816e2fbff1318690629b728a371219de7ecc4c48fbe8253882ff1d19e4c2a29`
- `crates/reader-epub/src/speech_cursor.rs`: `d98ae058de027978a7028f890b74b5428d953ceb7683fb0c317f91a0fb52d1c7`

`NarratorAudio.java` at packaging had SHA-256
`28e5437b0873178e3b5e2f1bab97f697de8801732ed35a5ae5169535fa1607ea`.
Both APK signatures and staged ONNX Runtime, eSpeak and voice-data assets were
verified. The packaged `libnarrator_android.so` hashes matched the respective
Rust builds: release `05c92343c22929eda5cad6a98ab47f51b47b956a068099afb73a88dba2e5fda7`,
benchmark `a8f6a6f32efd95393fafa107e470062c03ded57997b4a513f4f571fbdeb494b6`.
The staged JNI library and default `app-debug.apk` were restored to the normal
release-profile build after packaging the benchmark.

The host PCM queue tests and ARM64 benchmark-feature check passed separately.
Neither APK was launched on a physical Android device during this rebuild;
the build does not establish audio continuity, highlight accuracy or frame
performance.
