# Android preparation cancellation smoke

On 2026-11-08, the debug-instrumented `app-benchmark-prepare-guard.apk`,
SHA-256 `e95c1ca622c9b1d3b4d5bdb74eca04659fcc439a2b8aea52b9eb2dc72c0f0bef`,
was installed with `adb install -r --abi arm64-v8a` on the existing isolated
Android 15 x86_64 emulator. It used ARM64 translation, host GPU rendering,
and no audio output. No app or emulator data was cleared.

The companion normal debug APK `app-debug-cancel-prep.apk` has SHA-256
`470ac3c7b590173d32b7039e31aaf83e60fa747443bc611b177cd8f1c0537fe9`.
Both development APKs passed signature and packaged-asset checks. The emulator
checks used only the instrumented benchmark APK.

One standard trial each completed for [Leokani](leokani.json) on the sample
EPUB (60,000 PCM frames) and [Phonon](phonon.json) on the alphabetic fixture
(51,840 frames, four structurally valid display intervals). These are
functional emulator checks, not phone performance or acoustic validation.

For the cancellation check, the controller started a fresh Phonon benchmark
process and ran the retained [monitor](cancel-monitor.py), which watched
benchmark logcat events and invoked `cmd media_session dispatch stop` on the
first `model_load_start` event. The dispatch command returned zero. The
[monitor output](cancel-monitor.jsonl) records the observed run ID and host
monotonic observations; host and Android monotonic values are not compared.
The [filtered events](cancel-events.jsonl) for that run contain import,
reader-ready and model-load-start, with no model-ready, synthesis or PCM event
observed during the subsequent timeout. The reader displayed `Playback
stopped.` in the [immediate screenshot](cancelled-screen.png) and in the
[screenshot after the wait](cancelled-screen-final.png). The normal benchmark
runner correctly returned [incomplete](cancelled-startup.json), because its
required synthesis events were absent. This is expected for a cancelled run,
not a failed or successful speech-generation measurement.

This tests one cancellation during model startup. It does not deterministically
place cancellation between the Rust liveness check and Java's reset; that
specific interleaving is covered by the channel-gated host test in
`apps/android/src/prepare_guard.rs`. Neither check proves a physical phone's
speaker output, sentence continuity, memory use or word timing. A running ONNX
model operation is still non-preemptible.
