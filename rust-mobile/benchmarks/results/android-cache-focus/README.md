# Android cache and external playback controls smoke

Built 2026-11-08 from the local uncommitted workspace with Rust 1.97.1,
Android NDK 27.1.12297006, and the API 26 ARM64 linker. The normal APK uses
the optimized release profile; the benchmark APK uses the optimized benchmark
profile with debug assertions and instrumentation. Both are debug-signed.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-cache-focus.apk` | `285ab6ff83fa52a098a297f3a9c78afadb2b0d46a5b5d70e7d17c19803f81ff7` |
| `app-benchmark-cache-focus.apk` | `382098899a2dd4c6cae4b1dfa13ce6c385b2cbb66c8b96eec64c1be5e2bc3809` |

Both APK signatures verified with Android build-tools `apksigner`. The staged
ONNX Runtime, eSpeak native library and eSpeak voice assets passed
`scripts/verify-android-apk.sh`; the extracted `libnarrator_android.so` matched
the corresponding Rust output byte-for-byte. Both extracted libraries export
`Java_dev_gpui_mobile_NarratorAudio_nativeTrimCaches` according to `readelf`.
Normal JNI staging and `app-debug.apk` were restored after packaging.

Selected post-build source hashes, not an independently frozen snapshot:

| Source | SHA-256 |
| --- | --- |
| Android `Cargo.lock` | `22861761106b64c185f5bcb7f9c2f8e6513cdcbb438a3e4b76caaabf0702a74f` |
| Android `Cargo.toml` | `6e77360d21be38d98c2bb888c2891b24e8745c97bb0da4987ae405134b26819c` |
| Android `src/lib.rs` | `6031b14f57c532acc446b03ee927ffd38de5abcb20359051ec67462330c45c3b` |
| Android `src/audio.rs` | `2424d03866f3d18213b209e55c55115656fe764949acdc4dbfef3e24a587a1d9` |
| Android `src/playback_status.rs` | `b8aff7a39c859ed8da07d97677f523b5a0c1f70c2c41ece2c7c535db1e770c29` |
| Android `src/model_cache.rs` | `c642ae1dd581fce1b3db07907948426834a6ba970477d19c0e6ec310691be450` |
| Android `NarratorAudio.java` | `89c2151e11fa8919dd65f0b50c3d6ebaecf4bd91ef89fb5473a65b2f83168dee` |

## Emulator observations

An isolated Android 15 x86_64 Google APIs emulator ran the ARM64 APK through
native translation, with KVM, a virtual display and host rendering. Audio output
was disabled. A previously installed debug build, whose precise APK hash was not
captured, showed **Playing** while its playback button said **Resume** after an
external `cmd media_session dispatch pause` ([screenshot](before-pause.png)).
After installing `app-debug-cache-focus.apk` over that app without clearing its
synthetic book or models, external pause showed **Paused** and **Resume**
([screenshot](after-pause.png)); external play showed **Playing** and **Pause**
([screenshot](after-resume.png)). These are manual UI checks, not an automated
device test. Android rejected a direct shell broadcast of the protected
`AUDIO_BECOMING_NOISY` action, so headphone-disconnect handling was not tested.

After restarting the emulator app to reset the simulated process trim level,
the media session reported playing at 6,007 ms. An `am send-trim-memory
app.narrator.reader RUNNING_LOW` request succeeded; a subsequent media-session
snapshot was still playing at 21,022 ms. This checks only that an interruption
was not observed in that session; it does not independently prove that the
cache was evicted, verify idle eviction, or measure memory. The app's process
was not a physical device, and no audible sound or alignment accuracy was
verified.
