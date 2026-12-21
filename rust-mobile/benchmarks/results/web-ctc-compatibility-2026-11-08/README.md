# Browser CTC runtime feasibility

On 2026-11-08, one Linux x86-64 host experiment ran the same unsigned 91 MiB
CTC ONNX model on identical 16 kHz float32 speech using ONNX Runtime 1.23.2
native CPU and ONNX Runtime Web 1.23.2 WASM in headless Chrome for Testing
145.0.7632.6. The text was `the lighthouse shines brightly`; the input came
from a Phonon capture. The exact input and both outputs are retained as f32
files, with input/model hashes and tensor shape in `manifest.json`. The WASM
runtime used one thread. This establishes that this model can execute in this
desktop browser configuration; it is not integrated into the web reader.

Both outputs had shape 1 × 111 × 32 and finite scores. The maximum absolute
logit difference was 4.51, mean difference 0.792, and one of 111 frame-wise
argmax labels differed. Applying the **same Rust CTC decoder** to both outputs
with the same transcript produced three matching word intervals and one end
boundary differing by one 20 ms frame; see `browser.json` and
`ctc-comparison.json`. These observations are for one waveform, not evidence
of acoustic correctness or consistent cross-runtime timing. Different hardware,
ORT versions, browser limits, and quantization implementations may differ.

For this feasibility check only, the input was derived from a 16-bit WAV with
linear resampling. That is not the Android reader's band-limited resampler or
its original float PCM. Loading and inference timings include a local HTTP
server and uncontrolled host state; they are not Android or end-to-end web
benchmarks. Web integration still needs production-equivalent preprocessing,
text normalization with source provenance, a WASM CTC decoder, bounded worker
memory, offline model handling, scheduling, and human boundary annotations.
No browser word highlighting is enabled from this result.

The shared `reader-web` WebAssembly core now exposes the same Rust CTC token
decoder. `apps/web/test-ctc.mjs` runs the compiled browser WASM against the
retained browser logits and checks the resulting word frame intervals against
the native Rust decoder; it also checks invalid-shape rejection. This tests
decoder parity, not browser inference parity, source mapping, or playback.

To replay the exact retained input and native logits, copy this directory to
a fresh writable temporary directory (the probe writes browser logits), then:

```sh
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/benchmarks/web-ctc-probe/probe.mjs \
  /tmp/copied-ctc-probe rust-mobile/models/wav2vec2-ctc/model_uint8.onnx
cargo +1.97.1 build --release --offline --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin compare-ctc-logits
rust-mobile/benchmarks/context-chunks/target/release/compare-ctc-logits \
  rust-mobile/models/wav2vec2-ctc/vocab.json /tmp/copied-ctc-probe/native-logits.f32 \
  /tmp/copied-ctc-probe/browser-logits.f32 'the lighthouse shines brightly'
```
