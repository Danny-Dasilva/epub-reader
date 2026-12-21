# Preliminary desktop measurements, 2026-11-08

These are exploratory results, not an Android performance comparison. Host:
AMD Ryzen Threadripper 7970X, 64 logical CPUs, Linux x86-64 7.0.0-38; reported
host load around 35 and other builds/workloads were active. Browser: headless
Chrome 145, production Next.js build. Browser trials used fresh contexts but
warm OS/browser-process caches. Native runs were separate processes with warm
OS caches and three in-process synthesis iterations per model load. No cold
machine cache, peak memory, audio quality, acoustic timing, battery or Android
hardware measurements were performed.

The EPUB fixture is `e2e/fixtures/sample.epub`, 2,905 bytes, SHA-256
`95852307fe00567b0ddb1b7cfea0c574490cb0fdb94028ad2b5f6eccdc05a583`.
Native parse-only and web import-to-visible measure different operations; the
native parser's functional parity remains incomplete, so the results do not
establish a speedup.

The web worker and native Phonon received `Chapter 1, The Beginning`. Inflect
is the existing model on ONNX Runtime Web WASM; Phonon is a different quantized
model, voice and native Rust runtime. The models produced different audio lengths
and speech; these figures compare those product configurations, not execution
engines for equivalent inference. Web timings include worker message transfer;
the Phonon CLI times its first PCM chunk and complete generation. None measure
sound reaching a speaker. Raw data are in the adjacent JSON/JSONL files.

Native EPUB parser, 10 runs: see `linux-epub-2026-11-08.json`; web import and
Inflect inference, three browser contexts: `linux-web-2026-11-08.json`; native
Phonon, three processes with three inferences each:
`linux-phonon-2026-11-08.jsonl`. Commands are in the parent README.

**Parser result superseded:** `linux-epub-2026-11-08.json` measured an earlier
handwritten EPUB parser, since replaced with the ZIP/roxmltree implementation.
Keep it as historical raw evidence; it does not describe the current parser.
`linux-epub-zip-2026-11-08.json` is another historical run; the EPUB parser was
subsequently changed again. `linux-epub-zip-xml-2026-11-08.json` measured a
later ZIP/XML version on the same tiny fixture and host. Neither establishes
an end-to-end speedup over the web app.

`ctc-calibration-2026-11-08.json` contains the per-word proxy reference and
predicted boundaries for an exploratory offset calibration. A fixed training
split of 39 words selected a +40 ms end offset; it reduced end MAE on a
separately held-out 114 words from about 61 ms to 37 ms (p90 from 160 ms to
120 ms). The bounded correction prevents overlap with the next predicted word.
The reference labels were produced by another aligner and only spot-checked;
all four excerpts are Kokoro-synthesized, and both training and holdout share a
voice. Chunk boundaries use reference labels. This is **not** independent
hand annotation or evidence about Phonon, Leokani, mobile playback, or actual
listener-perceived boundaries. No calibration was applied to production.
Reproduce with the externally obtained `forced-alignment/validation-samples`,
after building `align-benchmark` and provisioning the CTC model:

```sh
ORT_DYLIB_PATH=/path/to/libonnxruntime.so python3 rust-mobile/benchmarks/ctc-calibration.py \
  --samples /path/to/forced-alignment/validation-samples \
  --model rust-mobile/models/wav2vec2-ctc/model_int8.onnx \
  --vocab rust-mobile/models/wav2vec2-ctc/vocab.json > /tmp/ctc-results.json
```
