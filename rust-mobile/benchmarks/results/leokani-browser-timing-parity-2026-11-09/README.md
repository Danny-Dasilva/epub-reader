# Native and browser Leokani duration ranges

Eight synthetic [sentences](input.json) were synthesized by the pinned native
eSpeak/Leokani path and by the current browser worker using full-data eSpeak
WASM, ONNX Runtime Web, and the same instrumented model. PCM **lengths**
matched for all eight; this is not a sample-by-sample audio comparison. For
the five sentences where the native frontend returned word ranges, the browser
returned the same source byte and sample-frame ranges. For the other three,
native returned no ranges, while the browser returned partial ranges and an
incomplete-highlighting warning. Those extra ranges cannot be checked for
native parity by this experiment and are not verified acoustic boundaries.

The raw [native output](native.json), [final browser comparison](comparison.json),
and [file hashes](hashes-final.txt) are retained. Browser worker, assets, input,
native output and comparison harness matched the recorded hashes after the run.
The native output was generated before its executable and asset hashes were
recorded, so those hashes alone do not prove native inputs were unchanged
during inference. The native eSpeak bundle's existing checksum manifest passed
afterward. Native and browser used different ONNX Runtime builds. Neither path
was listened to, independently annotated or run on an Android phone; matching
model durations does not prove audible timing accuracy.

An initial comparison was run before the browser frontend update. Its
[output](comparison-before-uncorrected.json) has **incorrect `sameRanges`
flags** because the original harness compared JSON object key order. The final
comparison used field-by-field equality and the updated frontend; the original
output and [hashes](hashes-before.txt) are retained to document the mistake.

To reproduce with staged web assets, the pinned native eSpeak bundle and a
compatible ONNX Runtime dynamic library, build the native benchmark binary and
run:

```sh
cargo +1.97.1 build --release --locked --offline \
  --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml \
  --bin leokani-web-timing-reference
ORT_DYLIB_PATH=/path/to/libonnxruntime.so \
rust-mobile/benchmarks/context-chunks/target/release/leokani-web-timing-reference \
  rust-mobile/assets/android/models/leokani-tts-7m \
  /path/to/libespeak-ng.so /path/to/espeak-data-parent \
  rust-mobile/benchmarks/results/leokani-browser-timing-parity-2026-11-09/input.json \
  /tmp/leokani-native-timing.json
BENCH_CHROMIUM_PATH=/path/to/chromium \
node rust-mobile/benchmarks/compare-leokani-timing.mjs \
  rust-mobile/benchmarks/results/leokani-browser-timing-parity-2026-11-09/input.json \
  /tmp/leokani-native-timing.json /tmp/leokani-timing-comparison.json
```
