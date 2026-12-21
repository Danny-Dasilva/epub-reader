# Corrected same-text host run, 2026-11-08

These are exploratory **desktop host** measurements, not Android timings and
not a quality-matched runtime comparison. They supersede the claimed matching
text in `../host-final-2026-11-08/current-web-alphabetic.json`, whose pre-fix
harness passed different text to the isolated worker. Raw earlier data remain
unchanged. The corrected harness records each isolated request's actual input.

All three products were invoked with `The lighthouse shines brightly.` The
current web application's isolated worker used Inflect with ONNX Runtime Web
WASM; Leokani used contextual G2P and native int8 ONNX Runtime; Phonon used its
Q8 native runtime. Voices, model architectures, speech durations, frontend,
threading, and execution runtimes differ. Leokani emits a complete sentence;
Phonon streams. Native measurements do not include Android CTC alignment or
speaker output. Web worker timings include message delivery but not audible
output. Nothing here establishes sound quality or word-boundary accuracy.

| Product and measurement | Three process results |
| --- | --- |
| Current web, isolated worker initialization | 636, 1080, 619 ms |
| Current web, first complete PCM | 857, 912, 833 ms |
| Current web, subsequent complete PCM (six runs) | 793–894 ms |
| Leokani, model and frontend load | 1092, 1027, 1082 ms |
| Leokani, first complete PCM including G2P | 60.6, 59.6, 60.0 ms |
| Leokani, subsequent complete PCM including G2P | 51.2–52.9 ms |
| Phonon, model load | 108, 107, 101 ms |
| Phonon, first generated PCM on first inference | 1327, 1076, 930 ms |
| Phonon, first complete PCM | 1942, 1555, 1365 ms |
| Phonon, subsequent complete PCM | 530–675 ms |

All six subsequent Phonon inferences produced first PCM in 104–136 ms. Audio
durations were 2.24 s for Inflect and Phonon and about 2.45 s for Leokani.
Leokani supplied four model-duration-derived word ranges, which are not
acoustically validated. The web worker used a fresh worker and three in-process
requests in each browser context; native results likewise used a fresh process
and three in-process requests. They do not represent cold operating-system
caches. The ordinary web reader's first request was a different chapter heading;
only the separately measured worker received the explicit matched text.

The web upload-to-first-visible sentence for the same 2,905-byte EPUB was
172, 153, and 151 ms. That includes the web UI, navigation, parsing and storage;
the native parser CLI does not measure an equivalent complete operation, so no
speedup is inferred.

The host was Linux x86-64 on an AMD Threadripper 7970X with Chromium 145; CPU
load, temperature and unrelated activity were not controlled. Linux 1-minute
load averages before runs were 32.57–35.09; each raw observation is in
`load-before.txt`. The three products ran sequentially in rotating order,
documented in `order.txt`, to reduce a fixed order bias; three samples are too
few to establish distributions. Results, stderr, invocation input, timestamps,
and before/after input hashes are retained here. The source and binaries whose
hashes are recorded did not change during this run. Git was dirty, and the
existing Next.js production build's BUILD_ID is recorded, but its exact source
state cannot be proven solely from that ID. ONNX Runtime was host 1.31.1, not
the Android packaged runtime.

To reproduce, build the two native binaries in release mode, start the current
production web app, then provide `BENCH_URL`, `BENCH_CHROMIUM_PATH`, and
`ORT_DYLIB_PATH` to `rust-mobile/benchmarks/run-matched-host.sh NEW_DIRECTORY`.
The script refuses to overwrite an output directory and validates the web
worker's actual requested text before reporting completion. It assumes the
documented local model directories and Linux eSpeak library; override or edit
those paths for another machine and record the change.
