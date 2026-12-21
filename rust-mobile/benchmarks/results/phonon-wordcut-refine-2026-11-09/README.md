# Experimental word-cut CTC refinement

This offline experiment tests whether re-aligning bounded audio segments can
improve the existing windowed CTC result without changing synthesized PCM.
First, the existing two-second-context windowed inference produces a global
word alignment. The experiment then chooses cuts near eight seconds at the
midpoint between adjacent estimated words, never inside one displayed source
range. It runs the existing full CTC aligner independently on each resulting
PCM slice and its corresponding spoken-word subset, then rejoins the intervals.
The method assumes the first pass chose correct word boundaries and assigns the
right transcript to each slice; an early error can trap the second pass. This
is a host-only research binary and is not wired into Android playback.

The comparison uses seven retained Phonon waveforms from the previous windowed
experiments. The reference is full-utterance CTC, **not human acoustic labels**.
Word boundaries below are merged by displayed source range; `>80 ms` is an
exploratory discrepancy threshold, not a validated quality target. The first
three inputs did not require a cut: their second pass is identical to the
full-utterance reference and must not be interpreted as evidence of improvement.

| Audio | Cuts (segments) | Coarse max / >80 ms | Refined max / >80 ms |
| ---: | ---: | ---: | ---: |
| 7.60 s | 1 | 20 ms / 0 of 58 | 0 ms / 0 of 58 |
| 8.88 s | 1 | 20 ms / 0 of 60 | 0 ms / 0 of 60 |
| 8.40 s | 1 | 40 ms / 0 of 56 | 0 ms / 0 of 56 |
| 13.76 s | 2 | 120 ms / 1 of 98 | 140 ms / 1 of 98 |
| 13.68 s | 2 | 20 ms / 0 of 96 | 20 ms / 0 of 96 |
| 27.52 s | 3 | 300 ms / 4 of 180 | 300 ms / 4 of 180 |
| 39.20 s | 5 | 840 ms / 24 of 78 | 840 ms / 27 of 78 |

For the repeated-number 39.2-second input, mean absolute source-boundary
disagreement increased from 228.7 ms to 258.7 ms. One uncontrolled x86-64 run
under a 6 GiB virtual-memory limit measured 3,068 ms for the initial windowed
pass plus 1,978 ms for refinement, versus 3,767 ms for full CTC. These are
not Android, thermal, first-audio, or power measurements. Short examples and
repetitive numeric audio do not cover natural long-form speech; some apparent
reference disagreements could be errors in either method. No listening or
human word-boundary annotation was performed. The results do not justify
shipping this candidate.

[Raw results](result.json) include per-source estimates and slice boundaries.
The retained PCM paths are under `/tmp` and may disappear. Their generation,
hashes, model details, and reproduction of the source fixtures are recorded in
[`phonon-windowed-2026-11-08`](../phonon-windowed-2026-11-08/README.md) and
[`phonon-alignable-long-2026-11-09`](../phonon-alignable-long-2026-11-09/README.md).
The 39.2-second PCM SHA-256 is `ef3556722b6fe514f503a030c983f5ee84a01fc105f938ff82b254a780bfc5a1`.
Experiment source SHA-256: `e87c5de8561c8b2dfe99ed6cb375d2114dbeba874cf24bb143684bbf28321416`;
aligner source SHA-256: `f5e7271df0e74f405b87a25fb666f04883ac53e6c61dc659c396f52a6d22063b`;
CTC model SHA-256: `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`;
vocabulary SHA-256: `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.

With retained inputs and local model assets, reproduce from the repository root:

```sh
cargo +1.97.1 build --release --locked --offline --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin phonon-wordcut-refine
export ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so
ulimit -v 6291456
rust-mobile/benchmarks/context-chunks/target/release/phonon-wordcut-refine \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx rust-mobile/models/wav2vec2-ctc/vocab.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/run.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/longer.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/over20.json \
  rust-mobile/benchmarks/results/phonon-alignable-long-2026-11-09/host-result.json > /tmp/phonon-wordcut-refine.json
```
