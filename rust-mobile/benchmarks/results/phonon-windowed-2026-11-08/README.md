# Experimental windowed alignment, 2026-11-08

This is an opt-in host experiment, **not enabled for Android playback**. It
normalizes each complete Phonon waveform once, infers overlapping acoustic
windows (up to 10 seconds with two seconds of context on each interior edge),
retains each 20 ms frame exactly once, then aligns the complete spoken
transcript against the stitched logits. It does not change playback PCM. A
60-second PCM cap, 16-million-cell alignment cap, model shape and finite-value
checks, and cancellation between inferences bound the candidate. A running
ONNX call cannot be interrupted. The full-utterance experiment-only oracle is
capped at 30 seconds; the shipping aligner remains capped at 20 seconds.

The measurements below compare word onset and offset with **full-utterance CTC,
not human annotation**. Both are estimates. The 80 ms comparison threshold is
exploratory and does not establish a quality target. Timings are single warm
Linux x86-64 host runs with ONNX Runtime 1.31.1, two inference threads and no
controlled contention; they are not phone measurements. Each sentence was
synthesized as one request, using the same Phonon voice for both alignments.

| Audio seconds | Words | Mean absolute boundary difference | Maximum | Boundaries >80 ms | Full CTC | Windowed CTC |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 7.60 | 29 | 0.34 ms | 20 ms | 0 / 58 | 457 ms | 588 ms |
| 8.88 | 30 | 3.00 ms | 20 ms | 0 / 60 | 479 ms | 662 ms |
| 8.40 | 28 | 2.86 ms | 40 ms | 0 / 56 | 429 ms | 691 ms |
| 13.76 | 49 | 5.51 ms | 120 ms | 1 / 98 | 771 ms | 1,179 ms |
| 13.68 | 48 | 2.29 ms | 20 ms | 0 / 96 | 774 ms | 1,159 ms |
| 27.52 | 90 | 8.56 ms | 300 ms | 4 / 180 | 1,703 ms | 2,269 ms |

The longer case exercises the previously uncovered >20-second condition. Its
90 returned intervals passed the existing monotonic, finite structural checks,
but the 300 ms discrepancy and absence of human labels prevent an accuracy
claim. Its process peak RSS was 1,152,844 KiB for the complete run, including
Phonon, cancellation check, full CTC, and windowed CTC; it is not isolated
alignment memory. Windowing was slower than full CTC in all six samples on
this host. Repeated-word, numeric, seam-edge, silence and difficult-prosody
coverage is insufficient; no Android memory, power, cancellation latency,
underrun or listening evidence was collected. The feature must remain gated.

Files `run.json`, `longer.json`, and `over20.json` include all source ranges,
word boundaries, audio lengths, logit differences, and timings. Full and
windowed logits intentionally differ (maximum per-value differences ranged
from 9.58 to 22.08), since the model is not context-independent. Replays using
the retained PCM reproduced every reported word boundary and frame count;
timing is expected to differ. The <=20-second full results also matched the
shipping `align_24khz` boundaries exactly. The later three cases verified
cancellation between inference windows and subsequent aligner reuse. Unit
tests cover grid tiling, receptive field size, and equality with the existing
normalizer on a short fixture. They do not establish acoustic correctness.

## Reproduce

The PCM is deliberately stored only in `/tmp`, which is ephemeral. To regenerate
PCM and results from the exact text in the checked-in JSON, with the local
model assets installed, run from the repository root:

```sh
cargo +1.97.1 build --release --offline --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin phonon-windowed-alignment
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
python3 rust-mobile/benchmarks/results/phonon-windowed-2026-11-08/reproduce.py \
  --model-dir /path/to/phonon-31m-en --pcm-root /tmp/windowed-phonon-pcm \
  --output-dir /tmp/windowed-phonon-results
```

Run again with `--replay` and the same PCM root to reuse the generated
waveforms. `/usr/bin/time -v` around an invocation measures the whole process,
not individual inference peak RSS. The source and model SHA-256 values below
identify this run; voices and paths must be pinned before comparing timing.

- Phonon q8 weights: `a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`
- Default voice: `f739e8c4c76ee7f92e7c94a82002748c8cd22e99582ac49f7b9b94cd63786e18`
- uint8 CTC model: `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`
- CTC vocabulary: `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`
- Experimental aligner source: `c70989811fcce60ecc808a6dfd035d3e7eae84aa2f69cf030b9e249cb1e7c080`
- Experiment binary source: `9abbc57a51b15dca89555b2050ba703d2c3456aa6b0e2b2837956b673c4c101d`
- PCM SHA-256 in table order: `4e9d2bb4042cc3c8b5b1c0de92289aec56641b9bde1570f4bb1babdeb1fa3c19`, `514b4312c4db2cb6529373e98a09ce61593003d0758297bd4b5d8c0148cf6709`, `b1fb292ca2e2c80103a261d6b48cb7c6f43111964aa13be550e0eae156501123`, `d9acf5a635743716fd2233871e7e206728684fa275b6b033c698c4e66b3cdbfa`, `26972207814726ae5c25bcfac67a16bb2cec756ef15efbaa70bcdc626ac6d091`, `b1f0d96f0b00271e06d7b2f465c9e85e884784dd4a71be9f094ee1095f55a533`.
