# Desktop host observations, 2026-11-08

These are not Android measurements. Runs were made on one AMD Ryzen
Threadripper 7970X host, Linux x86-64, using headless Chrome 145 for web and
release-mode Rust binaries. The host was shared and active; load averages were
often tens of runnable tasks, with other development/build activity. Trials
were sequential rather than interleaved. The numbers measure different app
implementations, models, workflows and outputs, and should not be interpreted
as a controlled runtime benchmark. `provenance.json` is a **post-run** source
snapshot; source and binaries could have changed while runs were underway.
Key source, model, runtime and voice hashes are in the SHA-256 files.

## Import

The small fixture is 2,905 bytes; the generated large fixture has 24 chapters
and 3,840 highly repetitive synthetic paragraphs: 26,684 compressed bytes,
1,343,087 expanded bytes, SHA-256
`840668bef2a14ef54a4a780cf1fe902b9095724db28e8c059442ffaca9740183`.
Recreate it with `benchmarks/generate-large-epub.py`. Both browser versions
used a fresh context per run but warm OS/browser-process caches.

| Boundary | Small, ms | Large, ms |
| --- | --- | --- |
| Current web app: upload to first visible sentence | 167.9, 138.4, 142.4 | 1000.1, 996.6, 574.6 |
| Rust/WASM prototype: upload to first visible sentence | 59.0, 48.2, 50.1 | 207.1, 203.6, 200.4 |
| Rust/WASM prototype: upload until persisted book appears in library selector | 60.6, 49.7, 51.1 | 208.6, 205.0, 201.6 |

The prototype renders **before** saving finishes. Its storage saves the
original EPUB and chapter progress; the current app stores a compressed parsed
book, and initializes TTS as the reader opens. The prototype lacks equivalent
audio and other functionality. These visible-output timings include file-input
transfer and different UI/persistence workflows; they do not establish parser
speedups. `wasm-web-*-pre-persistence.json` are earlier, superseded prototype
runs. The native Rust CLI parser's separate medians were 0.076 ms (small, 20
runs) and 29.125 ms (large, 10 runs); it excludes browser, storage and UI.

## Speech

All models received `Chapter 1, The Beginning`. The existing app uses Inflect
ONNX Runtime Web WASM; Leokani uses its aligned INT8 ONNX model, native eSpeak
and desktop ONNX Runtime; Phonon uses its q8 GGUF and native CPU backend. They
produce different voices and waveform durations. No attempt was made to match
acoustic quality, thread settings or word alignment. The existing app's
isolated worker delivered the entire first waveform in 690–785 ms, with
subsequent full-waveform requests 614–712 ms. Across three new Leokani processes
with ONNX Runtime **1.31.1**, model load was 787–817 ms, the first G2P + complete
waveform took 64.9–66.4 ms, and later complete outputs took 55.8–60.6 ms.
Across three Phonon processes, model load was 131–148 ms, first generated PCM
was 2016–3137 ms, and later first PCM was 190–296 ms; subsequent complete
waveforms took 1098–1208 ms. Leokani emits a complete waveform rather than an
early streaming chunk. None of these measure audible speaker onset, Android,
quality, energy, or word-boundary correctness. Both Leokani and Phonon reported
no verified source-word timings for this text.

The Leokani results are **historical eSpeak-only frontend measurements**. The
Android pipeline subsequently gained a contextual G2P frontend with eSpeak
fallback; this CLI did not measure that path. Subsequent host runs of the
current contextual-first path are in `leokani-current-numeric.jsonl` and
`leokani-current-alphabetic.jsonl`, again using ORT 1.31.1 on the shared host.
Three processes with three runs each loaded both frontends. For the numeric
heading, all runs fell back to eSpeak: load 1.10–1.37 s, later full PCM including
G2P 53.2–58.2 ms and no word mapping. For `The quick brown fox jumps over the
lazy dog`, the contextual path produced nine model-derived word ranges, load
1.08–1.14 s and later complete PCM including G2P 73.3–85.5 ms. Those ranges
are not verified acoustic boundaries. `phonon-alphabetic.jsonl` used the
alphabetic text. **Do not use `current-web-alphabetic.json` as a matching-text
comparison:** the pre-fix web benchmark reported the `BENCH_TTS_TEXT` value
while actually passing the reader's first request to its isolated worker. The
file reports a different regular request, `Chapter 1, The Beginning`; the
actual isolated text was not independently recorded, so its exact content
cannot be established from this artifact. Its raw output is retained unchanged.
The benchmark now records each text at the point it is sent to the worker.
Host load varied substantially, so the other runs are not controlled
quality-normalized or mobile comparisons.

`leokani.jsonl` used the distribution's ORT 1.23.2 and emitted thousands of
duplicate ONNX schema registration warnings; its timing validity is unknown.
`leokani-ort131.jsonl` avoids those warnings, but that host library differs from
the Android ORT AAR. Both raw sets are retained. Phonon and Leokani model
assets match the hashes in `current-source-and-model-sha256.txt`; the phonon
checkpoint is revision `8c64b55ec301728e2d1695bfea87a08a267d0c2d`, Leokani is
derived from revision `ba0beb24f7b124dc1eb297ffc28d01db892462bd`.

## Search

The 30,000-sentence in-memory synthetic microbenchmark reports Rust index
construction at 7.56 ms and process RSS from 13,404 to 21,700 KiB; Rust median
query times were 1.179 ms absent, 0.673 ms late match, and 0.015 ms for a common
query capped at 50 results. The current TypeScript search executed through
Node/V8 had median 1.851, 1.910 and 0.003 ms for the same queries. All result
counts matched. Rust caches an index while current web lowercases each query.
Node's runtime and transpiler inflate its process RSS; the raw RSS numbers do
not compare app memory or Android memory. The synthetic sentence set is not a
substitute for testing real books, and this does not assess Unicode completeness.
