# Missing Phonon aligner output

The Phonon CTC alignment path previously indexed ONNX Runtime's outputs by
`outputs["logits"]`. An otherwise valid ONNX graph with a different output
name caused ONNX Runtime's Rust wrapper to panic, rather than return an error
for the existing no-alignment fallback. A 141-byte synthetic identity graph in
`crates/reader-align/tests/fixtures/missing-logits.onnx` reproduces that case.
It has an `input_values` input but returns `not_logits`; it is not a speech model.
The same test failed with `no output named logits` against an isolated copy of
the old lookup, and passes with the checked lookup. The production and
experimental windowed paths now return `acoustic model did not return logits`.
This was not reproduced on an Android device, and no acoustic quality claim
follows.

With Rust 1.97.1 and locally provisioned ONNX Runtime 1.31.1, the ordinary
reader-align library suite passed (8 passed, 4 ignored); the experimental
windowed suite passed (11 passed, 4 ignored). The ignored synthetic-ONNX
regression was separately run and passed for both normal and experimental
paths. An additional real-model host check loaded the local CTC model,
aligned a local finite sample, and returned four structurally valid bounded
word intervals. Structural validity is not acoustic correctness. The real-model
check passed; it has no physical-device or performance interpretation.

```sh
# From rust-mobile/, with a provisioned ONNX Runtime shared library.
export CARGO_TARGET_DIR=/tmp/narrator-desktop-30
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
cargo +1.97.1 test --offline -p reader-align --lib
cargo +1.97.1 test --offline -p reader-align --lib --features windowed-experiment
cargo +1.97.1 test --offline -p reader-align --lib --features windowed-experiment incompatible_model_missing_logits_returns_error_without_panic -- --ignored
ALIGN_PROFILE_MODEL=/path/to/model_int8.onnx \
ALIGN_PROFILE_VOCAB=/path/to/vocab.json ALIGN_PROFILE_PCM=/path/to/lighthouse.f32 \
  cargo +1.97.1 test --offline -p reader-align --lib real_model_returns_bounded_word_intervals -- --ignored
```

The synthetic graph has SHA-256
`bd046beca1979918a20d811154b54ffdb7872edc1a2312bfd3eda57f66061055`;
the accompanying minimal vocabulary has SHA-256
`edbae6b7ac8b9cc912b2207ddd5ec6fd7856895a1aa65a660b201d1161cbd2b0`.
The synthetic identity graph may be regenerated with Python `onnx` by declaring
`input_values` (float `[1, samples]`), an Identity node, and output
`not_logits`, opset 13 and ONNX IR 9. No APK was built for this change.

## Optional G2P and Leokani speech outputs

The same issue affected named optional-G2P outputs `form`, `join`, OOV encoder
`memory` and OOV decoder `logits`, and positional Leokani magnitude/phase
outputs. Each now returns a descriptive error on a missing output. Output order
for the Leokani model is unchanged, and a real aligned Leokani model still
passed its existing long-audio fallback test on this host. The Android and
desktop reader code already falls back to eSpeak when `phrase_words` returns an
error. A host test deliberately replaced the contextual model with an
incompatible synthetic graph, observed the error, and then produced nonempty
eSpeak phonemes using the provisioned pinned eSpeak bundle. This validates the
shared components and the caller's fallback pattern, not Android end-to-end
playback. A missing required speech output remains an error, because there is
no model audio to play.

The five tiny synthetic ONNX files in `crates/reader-tts/tests/fixtures/`
independently omit phase, form, join, encoder memory, or decoder logits. The
previous output indexing panicked on missing form and phase in an isolated
pre-fix copy; the three ignored runtime tests pass after the fix. The default
`reader-tts` library suite passed 55 tests with 25 ignored, and the existing
real aligned-model audio fallback test passed separately. The [generator](generate-fixtures.py)
recreates both these tiny graphs and the aligner graph; regenerating with the
local Python `onnx` 1.23.2 produced matching SHA-256 checksums.

```sh
# From rust-mobile/, with separately provisioned assets and runtime.
export CARGO_TARGET_DIR=/tmp/narrator-desktop-30
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
export READER_G2P_DIR=/path/to/leokani/g2p
export READER_ESPEAK_BUNDLE=/path/to/espeak-bundle
cargo +1.97.1 test --offline -p reader-tts --lib
cargo +1.97.1 test --offline -p reader-tts --lib incompatible_ -- --ignored --test-threads=1
READER_LEOKANI_DIR=/path/to/leokani-tts-7m \
  cargo +1.97.1 test --offline -p reader-tts --lib real_model_audio_fallback_for_missing_provenance -- --ignored --test-threads=1
```

No APK was built for this revision. None of these tests establish perceptual
quality, physical-device timing, or an actual Android/desktop fallback UI.
