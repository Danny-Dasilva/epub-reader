# Wav2Vec CTC CPU threads: host exploration

On 2026-11-08, one Linux x86-64 Threadripper 7970X host run aligned the same
53,760 float32 samples and the transcript `The lighthouse shines brightly.`
with one through four ONNX Runtime intra-op threads. The input was converted
from the saved 16-bit Phonon WAV to normalized float32; the exact bytes are
retained in `input.f32.gz` and hashed in `input-hashes.txt`. The unsigned CTC
model and ONNX Runtime 1.31.1 are also identified there. The input is one
generated waveform, not a representative speech corpus or a human label.

Four model sessions were loaded concurrently. Four rounds rotated the order
in which each session ran; warm-up results are retained. All 16 runs returned
identical source and sample ranges. On this shared, uncontrolled host, the
observed alignment times were 173.6–188.3 ms with one thread and 74.8–106.2 ms
with four. See `runs.json` for every load, timing, order, and range. These are
not Android results: scheduling, thermal state, and other load were not
controlled, and this study does not measure startup, memory, energy, audio
quality, or acoustic timing accuracy. Thread contention may behave very
differently while TTS runs concurrently. **The app still uses two threads.**

To replay with a compatible host ONNX Runtime:

```sh
gzip -dc rust-mobile/benchmarks/results/align-thread-study/input.f32.gz > /tmp/align-study.f32
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
rust-mobile/benchmarks/context-chunks/target/release/align-threads \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  rust-mobile/models/wav2vec2-ctc/vocab.json /tmp/align-study.f32 \
  'The lighthouse shines brightly.'
```

Build the binary with `cargo +1.97.1 build --release --offline --manifest-path
rust-mobile/benchmarks/context-chunks/Cargo.toml --bin align-threads` first.
`Wav2VecAligner::load_with_threads` exists for controlled experiments; choosing
a production setting requires target-device measurements.
