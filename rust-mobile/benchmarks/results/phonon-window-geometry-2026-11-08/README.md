# Window-context sweep for Phonon alignment

This is a host-only, opt-in experiment. It does not alter playback or enable
windowed alignment in Android. It evaluates whether more context helps align
the long Phonon utterance that exceeded the shipping aligner's 20-second cap.

The test reused the six real synthesized PCM samples in
[`phonon-windowed-2026-11-08`](../phonon-windowed-2026-11-08/README.md), with
matching recorded SHA-256 values. Every full and 2-second-context word
boundary matched that earlier run. For each sample, the same CTC model aligned
the full waveform, then aligned overlapping windows with a six-second retained
hop and 2, 4, 6, 9, or 12 seconds of context on each interior side. All windows
use the original global preprocessing and one final complete-transcript CTC
alignment. The comparison reference is full-utterance CTC, **not human acoustic
labels**. A closer match to it is not proof of accurate word boundaries.

| Audio | Context | Mean absolute boundary difference | Largest difference | Boundaries >80 ms | Full CTC | Windowed CTC |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 27.52 s | 2 s | 8.56 ms | 300 ms | 4 / 180 | 1,751 ms | 2,489 ms |
| 27.52 s | 4 s | 9.00 ms | 280 ms | 4 / 180 | 1,751 ms | 2,944 ms |
| 27.52 s | 6 s | 7.78 ms | 300 ms | 3 / 180 | 1,751 ms | 3,952 ms |
| 27.52 s | 9 s | 5.00 ms | 300 ms | 2 / 180 | 1,751 ms | 4,822 ms |
| 27.52 s | 12 s | 5.44 ms | 320 ms | 2 / 180 | 1,751 ms | 5,794 ms |

Increasing context reduced the number of large disagreements in this one long
case, but did not remove them and made the worst disagreement slightly larger.
It also increased inference time. On the five shorter cases, maximum differences
at 2 seconds of context ranged from 20 to 120 ms. At 12 seconds of context,
those five cases matched full CTC exactly, in part because their windows can
cover much or all of each utterance. See [run.json](run.json) for every word,
geometry, timing and boundary. The strict >80 ms comparison uses a one
nanosecond tolerance to avoid counting a floating-point representation of
exactly 80 ms as greater than 80 ms; 80 ms is only an exploratory threshold.

These are single runs on a shared Linux x86-64 host using two ONNX Runtime
threads, with no randomized order or controlled load. The complete six-case
process peaked at 1,072,896 KiB RSS, including the model and all experiments;
this is not an isolated window peak or phone memory measurement. No acoustic
labels, listening test, physical-device latency, thermal, or battery results
were collected. The larger geometry is not suitable for production on this
evidence. The experimental API limits each window to 1,500 frames (30 seconds)
and total PCM to 60 seconds, and leaves the shipping cap unchanged.

## Reproduce

The source PCM lives in `/tmp` and may expire. Recreate it with the prior
experiment's instructions, or use the retained PCM at the paths in its JSON;
verify its hashes against that report first. From the repository root:

```sh
cargo +1.97.1 build --locked --offline --release \
  --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml \
  --bin phonon-window-geometry
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
/usr/bin/time -v rust-mobile/benchmarks/context-chunks/target/release/phonon-window-geometry \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  rust-mobile/models/wav2vec2-ctc/vocab.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/run.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/longer.json \
  rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/over20.json
```

The run used ONNX Runtime 1.31.1. SHA-256 values: aligner source
`ca9ce615fc51bae23a96334b1bc569dd7c4d3453f464bc724f4dd58fdf76394a`;
comparison source
`d08373b88046562764bbf1f72c5ea9b7dfceb7c76cac722d1a93ccfa893a1709`;
comparison executable
`3275cb81cae48f779ba616dc3726e73e2efa352f346083142a6351735b47103f`;
CTC model
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`;
vocabulary
`4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.
The feature-gated aligner unit tests passed: 10 passed, two model tests ignored.
