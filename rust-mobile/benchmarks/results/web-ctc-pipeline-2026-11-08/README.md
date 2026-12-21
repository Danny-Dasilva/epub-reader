# Browser CTC pipeline feasibility

On 2026-11-08, a local headless Chrome for Testing 145 on Linux x86-64
processed one retained `The lighthouse shines brightly.` Phonon waveform.
It used the compiled `reader-web` WASM transcript mapper and 24→16 kHz
preprocessor, the isolated ONNX Runtime Web 1.23.2 worker with the pinned
unsigned CTC model, and the shared Rust WASM CTC decoder. The retained input
was converted from the 16-bit capture WAV to float32. Hashes for input, model,
vocabulary, WASM and worker/test sources are in `hashes.txt`.

The browser produced four ordered, in-range source and sample intervals. In
this run all four matched a native CPU ONNX Runtime 1.23.2 alignment of the
same retained PCM exactly; see `result.json` and the native reference in
`crates/reader-web/tests/fixtures/phonon-native-alignment.json`. This is one
phrase, one browser and one desktop host. It does not prove acoustic timing
accuracy, cross-browser parity, model pronunciation, Android performance, or
that a listener hears the words at these sample boundaries.

This is an isolated integration test, not the web reader's playback path.
It serves local assets directly; first-download, offline caching, 91 MiB model
memory, cancellation through playback, long-chapter segmentation and UI
highlight scheduling remain unimplemented or unverified. Source ranges are
UTF-8 byte offsets and must be converted before indexing JavaScript strings.

Build `apps/web` using its README, stage the native unsigned CTC model and the
repository's pinned `onnxruntime-web` dependency, then run from `apps/web`:

```sh
BENCH_CHROMIUM_PATH=/path/to/chromium node test-ctc-pipeline.mjs
```
