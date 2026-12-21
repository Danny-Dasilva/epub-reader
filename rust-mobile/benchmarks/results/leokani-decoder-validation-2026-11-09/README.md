# Leokani decoder output validation

The shared Leokani decoder now checks model duration conversion, total, and
sample-offset arithmetic. Previously a corrupted integer duration tensor could
overflow the unchecked sum or sample multiplication: debug builds could panic,
and a release build could wrap the sum into the model's reported frame count.
The decoder now rejects such output before returning PCM or timing for that
model chunk. Earlier chunks in a stream may already have been submitted. The
inverse-FFT output-size calculation is checked as well. Duration tensors are
`i64`, so NaN and fractional values do not apply to that tensor; negative,
zero, mismatched, overflowing totals and overflowing sample offsets are tested.
Zero-duration token intervals retain their previous behavior.

PCM overlap normalization now rejects a non-finite final sample before
returning a chunk. Finite values use the same division and zero-envelope floor
as before; tests cover zero envelope and a tiny finite sample. This validates
while constructing PCM rather than adding a separate scan. It does not attempt
to correct, clamp or replace invalid audio.

From `rust-mobile/`, the current `reader-tts` library suite passed: 55 passed,
22 ignored. A real aligned-model fallback test also passed with locally
provisioned ONNX Runtime and model:

```sh
CARGO_TARGET_DIR=/tmp/narrator-desktop-30 CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib
READER_LEOKANI_DIR=/path/to/leokani-tts-7m ORT_DYLIB_PATH=/path/to/libonnxruntime.so \
  CARGO_TARGET_DIR=/tmp/narrator-desktop-30 CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib real_model_audio_fallback_for_missing_provenance -- --ignored --test-threads=1
```

The model check validates a successful generated stream on one Linux host, not
real-device audio, latency, or acoustic word-timing accuracy. No Android APK
was rebuilt or installed for this change. This is rejection of malformed model
output, not a measured sound-quality improvement.
