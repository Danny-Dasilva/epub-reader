# Phonon first-utterance cold-session overlap: host experiment

This experiment starts loading the unchanged CTC session in a background
thread while loading and synthesizing the first **whole sentence** with the
unchanged Phonon model. It then joins the CTC loader and runs the same
whole-sentence aligner on the complete generated PCM. The serial control loads
Phonon, then CTC, then synthesizes and aligns. Neither mode sends audio to an
output device. This is a candidate for cold model sessions, not a production
change; warm voice/aligner cache behavior is not measured.

On 2026-11-08, three independent processes per mode per sentence ran on a
shared, uncontrolled Linux x86-64 Threadripper 7970X host with ONNX Runtime
1.31.1. Existing model files were on disk but OS caches and thermal state were
not controlled. A short and a longer sentence used alternating run orders
(`serial-1 overlap-1 overlap-2 serial-2 serial-3 overlap-3`, then
`overlap-1 serial-1 serial-2 overlap-2 overlap-3 serial-3`).

| Phrase | Serial aligned-ready, ms | Overlap aligned-ready, ms | Serial max RSS, KiB | Overlap max RSS, KiB |
| --- | --- | --- | --- | --- |
| The lighthouse shines brightly. | 1478–1504 | 1306–1359 | 398772–402068 | 406772–414620 |
| Every morning the old keeper walks along the shore and checks the boats before the sun rises. | 2139–2240 | 1949–2030 | 446628–461132 | 455652–462180 |

The table reports process-internal time from just before session loading to
completion of CTC alignment. `/usr/bin/time` process RSS includes loading,
audio generation, alignment and result creation, and is a point-in-time peak,
not phone memory. Each process used about 31 user-CPU seconds for the short
phrase and 46 for the long phrase over roughly 1–2 seconds elapsed, reflecting
heavy host parallelism. The small sample, shared load and strongly different
desktop and phone hardware prevent an Android latency, power, thermal, or
memory conclusion. No first audible sample, audio underrun, sentence seam or
highlight accuracy was measured.

Each process produced a separate PCM waveform. All six short-phrase CTC range
sets match. For the long phrase, CTC boundaries varied by one 480-sample
(20 ms) step across some runs **within both modes**. All 12 PCM hashes differ;
sample-wise comparisons against each phrase's first serial run showed RMSE
around 1.3–3.7e-8 and maximum difference below 7e-7. These numbers are
diagnostic only: they neither establish audible equivalence nor prove the
concurrency caused the CTC differences. This experiment does not provide
human acoustic labels. It demonstrates that the isolated algorithm invokes
the same whole-sentence synthesizer and aligner, but does **not** establish
bit-identical PCM, stable predicted timestamps or quality across runs.

As an additional check, the retained `long-serial-1.f32` waveform was replayed
unchanged through the existing `align-threads` benchmark: all 16 alignments
across one to four intra-op threads returned the same intervals as that
capture. `fixed-pcm-align-threads.json` retains the output. This is one fixed
waveform and model/runtime combination; it is not a general determinism or
acoustic-accuracy guarantee.

JSON files contain per-run timestamps and source/sample ranges. The `.time`
files retain process resource observations. `pcm-hashes.txt` identifies exact
raw 24 kHz mono float32 output; the PCM files are retained under
`/tmp/narrator-phonon-cold-overlap/` and may be removed by the host. Artifact
hashes were captured after the run in `artifact-hashes.txt`; they do not prove
that files were unchanged throughout it.

Build and run one mode from the repository root (use a new PCM output path):

```sh
cargo +1.97.1 build --release --offline \
  --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin phonon-load-overlap
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
PHONON_OVERLAP_PCM_PATH=/tmp/phonon-overlap-example.f32 \
rust-mobile/benchmarks/context-chunks/target/release/phonon-load-overlap overlap \
  rust-mobile/assets/android/models/phonon-31m-en \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  rust-mobile/models/wav2vec2-ctc/vocab.json 'The lighthouse shines brightly.'
```

To consider Android integration, test cold and warm caches, serialized voice
replacement, memory pressure and cache invalidation, cancellation while either
model loads, errors, peak memory, CPU contention and first audible output on
representative physical devices. Listening and independently annotated word
boundaries remain necessary. Preserve existing fallback if CTC loading fails.
