# Experimental Phonon window ensembles

This host-only experiment compares a simple ensemble against full-utterance
CTC. It averages raw per-frame logits from two overlapping-window runs, then
performs one global forced alignment using the complete transcript. Audio PCM
and its spoken text are unchanged. The comparison is **not a human timing
reference**, and nothing here enables this method in Android.

The six real Phonon waveforms are the same retained, hash-pinned audio from
[the earlier experiment](../phonon-windowed-2026-11-08/README.md). Replayed
full and 2 s, 4 s and 9 s single-context word boundaries exactly reproduced
[the geometry sweep](../phonon-window-geometry-2026-11-08/run.json). The
2 s + 4 s and 2 s + 9 s variants each require both model passes. They share a
6-second retained hop; context is on each interior side. The threshold is an
exploratory strict >80 ms with a 1 ns floating-point tolerance.

| Audio | Candidate | Mean absolute boundary difference | Worst difference | Boundaries >80 ms | Inference total |
| ---: | --- | ---: | ---: | ---: | ---: |
| 13.76 s | 2 s | 5.51 ms | 120 ms | 1 / 98 | 1,075 ms |
| 13.76 s | 2 s + 4 s | 4.29 ms | 120 ms | 1 / 98 | 2,565 ms |
| 13.76 s | 2 s + 9 s | 2.04 ms | 60 ms | 0 / 98 | 3,025 ms |
| 27.52 s | 2 s | 8.56 ms | 300 ms | 4 / 180 | 2,183 ms |
| 27.52 s | 4 s | 9.00 ms | 280 ms | 4 / 180 | 3,157 ms |
| 27.52 s | 9 s | 5.00 ms | 300 ms | 2 / 180 | 5,046 ms |
| 27.52 s | 2 s + 4 s | 8.44 ms | 280 ms | 4 / 180 | 5,340 ms |
| 27.52 s | 2 s + 9 s | 6.89 ms | 300 ms | 4 / 180 | 7,229 ms |

The shorter four cases, complete per-word results and decode times are in
[run.json](run.json). Timings are one shared, uncontrolled Linux x86-64 host
run with two ONNX Runtime inference threads, and include each window's normal
alignment but exclude the extra ensemble decode. They do not predict Android
performance. Process maximum RSS was 847,016 KiB for all six cases and all
variants, not a per-pass memory measurement. Ensemble averaging did not remove
the large disagreement and added substantial work; it is not a production
candidate on this evidence.

Nor is agreement between two windows a reliable correctness gate on this
sample: in the 27.52 s case, the 2 s context's `cinnamon` end differed from
full CTC by 300 ms while the 2 s and 4 s results differed by only 20 ms; the
`childhood` end differed from full CTC by 140 ms while the two windows agreed.
The full result may itself be wrong. Independent acoustic labels remain needed.

## Reproduce

The generated PCM files are in `/tmp` and may expire; recreate them with the
earlier experiment's instructions. From the repository root:

```sh
cargo +1.97.1 build --locked --offline --release \
  --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml \
  --bin phonon-window-ensemble
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
rust-mobile/benchmarks/context-chunks/target/release/phonon-window-ensemble \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  rust-mobile/models/wav2vec2-ctc/vocab.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/run.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/longer.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/over20.json
```

The feature-gated aligner suite passed 10 tests, with two model tests ignored;
this experiment separately ran the real model. SHA-256 for the experiment
source was `e48082b1f0992826d8324772c57c47745305e0cb47af6d9847c337aa451fdb14`,
the aligner source was
`40bcf4f92a7e817d49c4aa800e143a825ce1f39ec5d05065b430c8910b3aa325`,
and the executable was
`36170996de1fd7304bd57feb125ae23df6227d83a6199cb58b43ad106cf3ae7c`.
