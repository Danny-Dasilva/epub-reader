# Desktop eSpeak bundle: Linux validation

On Linux x86-64, the provisioner built revision `c644946a0f59c7d21a120d220aba475d6916e1f1` from a clean checkout. The resulting shared library SHA-256 was `fbf2c8ceb0e954b3c55b5651d003069ee3d3dedae53fddb0bc4c4ac9ee6f6277`; `sha256sum -c SHA256SUMS` passed. Hashes may vary with compiler and environment. The script refused to overwrite the existing bundle on a second invocation.

The desktop suite passed **30/30**, including three normally ignored native-output tests, with the new bundle and a null ALSA sink. A second run of the Leokani native-output test passed with the library in a directory without voice data and `NARRATOR_ESPEAK_DATA` pointing to the provisioned data. Unit checks also cover explicit-library precedence, an incomplete bundle, and default executable-adjacent selection. A direct phoneme probe against this library produced ten groups for ten repetitions each of `I`, `w`, `x`, and `b`; the older system eSpeak tested previously suppressed repetitions after three. The probe checks phoneme output, not sound quality.

Reproduction on the tested host (paths are local prerequisites; replace them with equivalent provisioned assets):

```sh
# From the repository root; output must not exist.
bash rust-mobile/scripts/build-espeak-desktop.sh /tmp/epub-espeak-ng /tmp/narrator-espeak-bundle31
(cd /tmp/narrator-espeak-bundle31 && sha256sum -c SHA256SUMS)
sed -e 's|/usr/lib/x86_64-linux-gnu/libespeak-ng.so.1.1.51|/tmp/narrator-espeak-bundle31/libespeak-ng.so|' \
    -e "s|l.espeak_Initialize(2,0,None,0x8000)|l.espeak_Initialize(2,0,b'/tmp/narrator-espeak-bundle31',0x8000)|" \
    rust-mobile/benchmarks/results/espeak-repetition-2026-11-09/system-probe.py > /tmp/narrator-espeak-probe31.py
python3 /tmp/narrator-espeak-probe31.py | rg "^'w' 10|^'I' 10|^'x' 10|^'b' 10"
printf 'pcm.!default { type null }\n' > /tmp/narrator-alsa-null-smoke.conf
unset NARRATOR_ESPEAK_LIBRARY NARRATOR_ESPEAK_DATA
export PKG_CONFIG_PATH=/tmp/narrator-pkgconfig
export LIBRARY_PATH=/tmp/narrator-desktop-link
export RUST_FONTCONFIG_DLOPEN=on
export CARGO_TARGET_DIR=/tmp/narrator-desktop-30 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
export NARRATOR_PHONON_MODEL=/tmp/epub-phonon-pinned
export NARRATOR_LEOKANI_MODEL=/home/danny/Documents/personal/epub-reader/rust-mobile/models/leokani-tts-7m
export NARRATOR_ESPEAK_BUNDLE=/tmp/narrator-espeak-bundle31
export ORT_DYLIB_PATH=/tmp/epub-onnx-venv/lib/python3.14/site-packages/onnxruntime/capi/libonnxruntime.so.1.31.1
export NARRATOR_TTS_VOICE=leokani NARRATOR_DESKTOP_NULL_SMOKE=1
export ALSA_CONFIG_PATH=/tmp/narrator-alsa-null-smoke.conf
cd rust-mobile/apps/desktop
cargo +1.97.1 test --locked --offline -- --include-ignored --test-threads=1

# Explicit data override, with no data directory in the bundle itself.
mkdir /tmp/narrator-espeak-library-only31
ln -s /tmp/narrator-espeak-bundle31/libespeak-ng.so /tmp/narrator-espeak-library-only31/libespeak-ng.so
NARRATOR_ESPEAK_BUNDLE=/tmp/narrator-espeak-library-only31 \
NARRATOR_ESPEAK_DATA=/tmp/narrator-espeak-bundle31 \
  cargo +1.97.1 test --locked --offline audio::tests::leokani_runs_through_native_output_on_explicit_test_device -- --ignored --test-threads=1
```

`PKG_CONFIG_PATH` and `LIBRARY_PATH` pointed to host-specific ALSA and xkbcommon development metadata/link symlinks, as described in the desktop README. The environment printed three `Failed to create stream fd: Operation not permitted` messages, but both test commands exited successfully. The tests used local ONNX Runtime and voice assets; they do not provision those dependencies.

The null sink discards audio, so these results do not validate listening quality, physical playback latency, alignment, or transition smoothness. macOS and Windows were not built or run. Their existing explicit-library path is preserved in the platform-neutral selector, including passing an explicit data path through unchanged, but cross-platform behavior and bundle library naming remain unverified. The bundle build script is Linux-only. An explicit data override can select data incompatible with a library; the caller remains responsible for that choice.
