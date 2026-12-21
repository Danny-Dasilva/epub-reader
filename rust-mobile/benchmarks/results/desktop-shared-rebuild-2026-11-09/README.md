# Linux desktop rebuild and null-output validation

The desktop client was rebuilt from the current shared crates on Linux x86-64 with Rust 1.97.1, in an isolated `/tmp/narrator-desktop-30` Cargo target. The executable is a **dev-profile build with debug information disabled**, not a release-performance build. Its SHA-256 and model/runtime hashes are in [hashes-after.txt](hashes-after.txt); the temporary executable may be removed by the system. The pre-existing workspace executable was not replaced and retained its original hash.

The ordinary desktop suite passed 24 tests. All three normally ignored native-output tests also passed with a deliberately configured ALSA `null` sink: Phonon, Leokani, and a long Leokani utterance spanning multiple contiguous timeline entries. Separately, the rebuilt executable's legacy pipe smoke captured 59,520 finite, non-silent Phonon samples using a temporary fake player. A null sink and fake player discard sound: these checks do not validate audible output, physical timing, phonetic accuracy, naturalness or macOS/Windows.

The original long-utterance smoke test initially failed because it truncated the fixture to a synthetic title sentence that narration skips. Keeping the first spoken sentence still yielded only one chunk: the host eSpeak library rendered the fixture's 99 repeated standalone `w` tokens as only three pronunciations (30 Leokani tokens). The test now uses a separate [alternating-letter synthetic EPUB](../../fixtures/leokani-long-alternating.epub), asserts that the actual active frontend produces more than 400 model tokens, and retains the strict multiple-contiguous-chunk assertion. On this run the eSpeak fallback produced 734 tokens; the revised test passed. This is a fixture correction, not evidence that eSpeak always preserves repeated input or that chunk transitions sound natural.

[Before hashes](sources-before.sha256) cover the desktop and shared crate source files plus selected manifests. On comparison after the run, only `apps/desktop/src/audio.rs` differed, reflecting the test correction. The new fixture and `apps/android/src/playback_status.rs` (imported by the desktop) were hashed only afterward, so their before/after identity was not independently recorded. The shared worktree and dependencies were not hermetically frozen.

To reproduce with locally provisioned models, eSpeak, ONNX Runtime, and a dedicated ALSA null configuration, use a new temporary Cargo target and set `PKG_CONFIG_PATH`, `LIBRARY_PATH`, `RUST_FONTCONFIG_DLOPEN`, `NARRATOR_PHONON_MODEL`, `NARRATOR_LEOKANI_MODEL`, `NARRATOR_ESPEAK_LIBRARY`, `ORT_DYLIB_PATH`, `NARRATOR_TTS_VOICE=leokani`, `NARRATOR_DESKTOP_NULL_SMOKE=1`, and `ALSA_CONFIG_PATH` before running from `rust-mobile/apps/desktop`:

```sh
CARGO_TARGET_DIR=/tmp/new-desktop-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --locked --offline -- --include-ignored --test-threads=1
CARGO_TARGET_DIR=/tmp/new-desktop-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 build --locked --offline
```
