# Long-sentence CTC resource comparison on one host

On the existing two [numeric-prose fixtures](../phonon-long-numeric-prose-2026-11-09/), fresh Linux x86-64 processes loaded only the CTC aligner and aligned the exact previously generated Phonon float PCM. Full and windowed CTC used separate processes; no Phonon model or app was loaded. Three runs per method and fixture used two ONNX Runtime threads, a 6 GiB virtual-address limit, and alternating order. All returned boundaries exactly matched the respective earlier comparison. This is not acoustic ground truth.

| PCM duration | CTC method | Alignment ms, median (range) | Process peak RSS KiB, median (range) |
| --- | --- | ---: | ---: |
| 29.28 s | Full | 1,870.7 (1,870.4–1,929.2) | 706,068 (704,968–708,024) |
| 29.28 s | Windowed | 2,581.9 (2,572.6–2,779.5) | 470,480 (468,756–473,716) |
| 24.80 s | Full | 1,514.6 (1,512.5–1,521.1) | 588,252 (587,956–588,404) |
| 24.80 s | Windowed | 2,094.2 (2,061.2–2,251.8) | 468,924 (467,424–471,388) |

RSS includes the process, runtime, CTC model, PCM bytes and float copy, logits, and alignment allocations. It is not an isolated model allocation or total app memory. Model loading was excluded from the alignment time but included in process RSS; individual load timings, output checks and `/usr/bin/time -v` measurements are in this directory. OS caches were potentially warm; CPU, thermal conditions and system load were not controlled (load average began at 28.18/23.20/18.56). This is one host and two synthetic sentences, not Android, first-audible latency, power or a quality evaluation.

For these cases the windowed process used less peak RSS but took longer. Its memory and latency on a physical phone, behavior alongside Phonon and AudioTrack, cancellation latency, and acoustic accuracy remain unknown. The [repeated-number stress case](../phonon-alignable-long-2026-11-09/) found much greater disagreement between CTC variants. The windowed aligner remains experimental and disabled in playback.

Input, source, binary, model and runtime hashes were recorded before and after the runs and matched. Raw f32 PCM remains only under `/tmp/narrator-long-prose23/` and may disappear; regenerate it as documented in the fixture report. To reproduce one run after preparing those files:

```sh
cd rust-mobile
cargo +1.97.1 build --locked --offline --release --manifest-path benchmarks/context-chunks/Cargo.toml --bin phonon-window-rss
export ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so
ulimit -v 6291456
/usr/bin/time -v benchmarks/context-chunks/target/release/phonon-window-rss window \
  models/wav2vec2-ctc/model_uint8.onnx models/wav2vec2-ctc/vocab.json \
  /tmp/narrator-long-prose23/case-0.f32le \
  benchmarks/results/phonon-long-numeric-prose-2026-11-09/result.json 0
```

Use `full` for the other variant and change both case arguments for case 1. The executable rejects changed boundary results, so use the same model, PCM and runtime hashes when reproducing this comparison.
