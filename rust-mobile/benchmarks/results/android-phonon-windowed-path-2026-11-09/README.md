# Android windowed-CTC diagnostic path

This source change exposes the existing `reader-align/windowed-experiment`
only through `benchmark-phonon-windowed-align`, which also enables the
assertion-only `benchmark` feature. The normal full-sentence path uses the
normal CTC aligner through 480,000 frames (20 seconds at 24 kHz). The
diagnostic routes 480,001 through 1,440,000 frames to windowed CTC, forwards
playback cancellation to that implementation, and rejects larger input before
inference. Failure keeps the existing unaligned-audio warning and does not
invent timings. A successful long-sentence result shows an experimental-timing
warning. Neither default Android behavior nor the 20-second production limit
changes.

Three standalone policy tests cover the inclusive limits, short-path routing,
error propagation, and rejection before inference. Offline locked ARM64
`cargo +1.97.1 check --profile benchmark --features
benchmark-phonon-windowed-align --target aarch64-linux-android` passed in a
separate copied target directory. Normal release checking passed; a release
build with this feature and a combination with lazy alignment each failed at
their intended compile guard. Tested source hashes are in [sources.sha256](sources.sha256).

## Emulator execution

One fresh API 35 x86-64 emulator ran the separately built ARM64 diagnostic APK
under translation, with audio disabled and the synthetic 39-repetition numeric
fixture from the previous long-stream experiment. The installed APK, fixture,
and six guest Phonon/CTC files matched host hashes. All 68 selected
Android/audio/aligner source files in [the before-build manifest](build-sources.sha256)
still matched after the Rust build; this does not establish full dependency or
toolchain provenance. The private AVD, ADB server and display were removed.

The [raw benchmark](benchmark.json) reports 954,240 PCM frames (39.76 s), 156
normalized spoken words, and 39 merged, ordered in-range display intervals.
Alignment completed 130.51 s after synthesis completion; the first output-write
attempt occurred 239.91 s after synthesis began. This is one uncontrolled
translated-emulator observation, not phone latency or a performance
comparison. Debug instrumentation perturbs timing; the harness stopped at the
first output write and did not establish drain, warning display, cancellation,
or complete playback. The intervals are model estimates, not acoustic ground
truth. This synchronous diagnostic is unsuitable as a production default
without further performance work, independent annotations, listening, and
physical-device tests.

An initial private-emulator run did **not** exercise alignment: the manually
staged file `rust-mobile/assets/android/models/wav2vec2-ctc/model_int8.onnx`
had SHA-256 `a4249bb7b7bcbe391be19980922b0523c0907e976a9e5d5aabfadb40fcea5058`,
the older signed model, and ONNX Runtime reported an unsupported ConvInteger
node. [Raw results](attempt1/benchmark.json) reported `available: false` and
zero words. The application's current installer and the provisioning script
instead select the pinned unsigned model SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`
under the historical `model_int8.onnx` filename. This identifies a stale
local staging file, not the state of any physical device. It was not changed.

Further experiments should test warning display, cancellation, >60-second
failure, full playback, memory and underruns, and compare against a baseline
in fresh isolated processes. Audio-disabled
emulator output can establish neither audible quality nor accurate boundaries;
independent word labels, sentence listening and physical-phone measurements
are required before using this in a normal app. Windowed and full CTC have
disagreed materially on [repeated-number inputs](../phonon-repeated-number-clips-2026-11-09/README.md).
