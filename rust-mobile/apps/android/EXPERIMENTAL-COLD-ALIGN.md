# Experimental Android cold-align overlap

`benchmark-cold-align-overlap` is an opt-in debug benchmark feature. It starts
the Phonon CTC cache lookup/load on a dedicated worker while the existing
whole-sentence synthesizer generates PCM. The worker owns the aligner cache
lock, receives one PCM vector and transcript at a time, and returns the same
vector and complete-sentence CTC estimates through capacity-one channels.
The normal and ordinary `benchmark` builds continue using serial loading.

The experimental path fails explicitly if one synthesized sentence exceeds
20 seconds of 24 kHz PCM; it does not silently truncate or behave identically
to the default reader for longer sentences. The vector limit excludes model
and allocator overhead, model-internal buffers, and AudioTrack. A single
generated chunk can temporarily exist before the limit is checked. Inference
and ONNX session creation cannot be interrupted mid-call; cancellation stops
further handoffs and discards completed results, and worker shutdown may wait
for the current operation. The voice lock stays held before the alignment
worker acquires the aligner lock, preserving the existing cache/trim lock
order. There is no production setting or automatic device selection.

For this feature only, the `model_ready` benchmark event can precede aligner
loading and has `alignment_pending: true`. Use the separate
`experimental_aligner_load_start` / `experimental_aligner_load_complete`
events plus `first_output_write_start`; do not treat `model_ready` as
equivalent to the serial build's model-ready event. An output write attempt
does not establish audible output.

The handoff helper has deterministic tests for cancellation while loading,
full channels, disconnected channels, preserved PCM, and a loader-error
response. The ARM64 Android feature and ordinary benchmark builds passed
`cargo check`; these tests do not establish audio quality, acoustic timing,
Android speedup, thermal behavior, or real-device memory use. Do not promote
the feature to the default path until those are measured on representative
phones and sentence transitions and word timing are independently evaluated.

Using the NDK environment described in the Android README, build the debug
instrumented variant with:

```sh
cargo +1.97.1 build --locked --offline --profile benchmark \
  --features benchmark-cold-align-overlap --target aarch64-linux-android
```

Package it only in the debug APK using the existing benchmark procedure, then
compare identical fixtures and cache states against the ordinary benchmark
build. Save both APK hashes, raw events, cancellation, failure, memory, CPU,
thermal and audio-output measurements. This feature is not a release build.
