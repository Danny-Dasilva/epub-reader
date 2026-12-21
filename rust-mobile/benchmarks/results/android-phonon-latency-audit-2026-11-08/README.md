# Android emulator Phonon first-sentence latency audit

Two exploratory first-sentence observations on the existing Android 15 x86-64
emulator with ARM64 translation and audio disabled, 2026-11-08. These are not
physical-phone measurements. The benchmark APK was
`app-benchmark-underrun-status.apk`, SHA-256
`8e504a7c7c6f32033e01f630274e05af3177e8c280016dc0fc00c2054143a2ec`.
The benchmark instrumentation emits each event once, so these are **first
sentence only**; it does not measure every later synthesis or alignment.

| First sentence | PCM length | Synthesis to complete PCM | Complete PCM to alignment result | Synthesis to first write attempt | Structural alignment |
| --- | ---: | ---: | ---: | ---: | --- |
| Chapter 1. | 1.60 s | 4.027 s | 0.00085 s | 4.038 s | 0 words, not valid |
| The bright lighthouse shines. | 2.16 s | 5.048 s | 3.663 s | 8.722 s | 4 words, valid ranges |

The numeric heading did not produce a valid word alignment, so its short
alignment-result time is not a CTC inference performance measurement. In the
alphabetic case, both synthesis and alignment independently exceeded the PCM
duration. The serial dependency delays its first output by about four times
the generated duration. This suggests investigating inference and CTC costs,
but the first sentence precedes the steady-state window and cannot establish
which of the five later underruns in the heading fixture occurred at sentence
boundaries or why. Valid ranges are a structural check, not acoustic accuracy.
The audio-disabled emulator cannot establish audible gaps.

## Per-sentence producer trace

A later single run used the same three-chapter short fixture as the underrun
study, with the opt-in `benchmark-sentence-trace` APK (SHA-256
`cd612d1df1311af4e8a5691a225f9d3c2bf7b3770bf18bef9e4f3e64440b1503`).
The trace associates each producer event with a sentence index and an input
SHA-256, while keeping existing once-per-run events unchanged. This build
reported five AudioTrack underruns before final drain; it does not identify
where in the stream they occurred.

Three instances of the alphabetic sentence `The lighthouse shines.` each
generated 2.00 seconds of PCM. Their synthesis times were 4.267, 4.262, and
4.261 seconds, followed by 3.310, 3.264, and 3.218 seconds for valid structural
alignment. Three generated chapter headings produced 1.60, 1.68, and 1.68
seconds of PCM; synthesis took 4.076, 3.806, and 3.887 seconds. Those headings
had no valid word ranges and returned without meaningful CTC inference, so
their sub-millisecond alignment-result times cannot be used for a CTC speed
comparison. Both synthesis and valid CTC were individually slower than the
audio duration for the repeated sentence in this run. The values describe the
instrumented producer on an emulator with uncontrolled load, not audible gap
durations, acoustic accuracy, or phone performance.

`sentence-trace.jsonl` contains only this run's benchmark log records;
`sentence-trace-benchmark.json` contains its ordinary harness result and
`sentence-trace-summary.json` is the analyzer output. Recreate the summary with:

```sh
python3 rust-mobile/benchmarks/analyze_sentence_trace.py \
  9db8ee9b-c8b3-40fd-bb3d-e7660298fa78 \
  rust-mobile/benchmarks/results/android-phonon-latency-audit-2026-11-08/sentence-trace.jsonl
```

The trace emits at most 64 sentences per run and hashes input rather than
logging additional book text. It uses fresh benchmark processes to prevent
cross-session attribution. Instrumentation incurs extra logging and hashing;
there is no independent estimate of this overhead. Missing events remain
missing rather than being treated as zero. It does not trace presented audio.

The first row is from `../android-underrun-smoke-2026-11-08/phonon-feed-status.json`
using fixture SHA-256
`03d42463f078892838381f1e64710cee7608fff31c52a56ba4554b4e80a2193f`.
The second is `alphabetic-first-sentence.json` using
`../../fixtures/phonon-alphabetic.epub`, SHA-256
`cd70d1caf661d9ae385530e1ef08ce18405a3d85e1d80b259d0edf1799b8ef03`.
Both used one trial, existing model and OS caches, and uncontrolled host load.
The alphabetic command was:

```sh
python3 rust-mobile/benchmarks/android-device.py --serial emulator-5580 \
  --fixture rust-mobile/benchmarks/fixtures/phonon-alphabetic.epub \
  --mode native --trials 1 --timeout 120 --model phonon \
  --adb /path/to/android-sdk/platform-tools/adb
```

`xn` 0.2.13 reads `RAYON_NUM_THREADS` when constructing its lazily initialized
worker pool; changing it afterward does not resize that pool. A useful Android
experiment would vary thread width in fresh processes before any xn tensor
operation, capture the effective initialized pool width and actual generated
PCM for each trial, and separately record CTC runtime threads, memory, thermal
state and audio output. The app process does not inherit the invoking ADB
shell's environment, and the current harness has no way to set or verify xn
width before pool creation. Merely setting a shell variable or reading it back
after startup would not prove the configured pool size. Keep production defaults
until those controls and physical-device quality measurements exist.
