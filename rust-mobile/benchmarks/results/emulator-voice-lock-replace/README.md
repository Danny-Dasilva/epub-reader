# Cancelling a playback job waiting for Sky

On 2026-11-12 two disposable, silent Android 15 x86-64 emulators with ARM
translation ran diagnostic APK SHA-256
`8c721ee6d460042a6d8c45e5325192899d58f49bdfc154a59f09d4b4126ce679`.
They used the [two-sentence synthetic book](../emulator-sky-next-transition/book.json),
local Sky and eSpeak, and the unsigned Android CTC model with precise timing.

In the [first run](../emulator-voice-lock-cancel/events.log), a seek started
job 1 while the first sentence was synthesizing; returning to the library
cancelled the waiting job. Its cancellation marker appeared 151 ms after the
voice-lock wait marker, and the already-running synthesis ended about 21 seconds
later. No first-output marker was recorded. This measures time between those
markers, not input-to-cancellation latency.

In the [replacement run](events.log), the same sequence cancelled job 1, then
Resume requested job 2. Job 2 waited for the original inference to release the
voice lock and later submitted audio. The cancelled job had no first-output
marker. The sampled crash buffers in both runs were empty.

Three focused lock tests and two existing prepare/cancellation tests passed.
The normal Android release and no-default-features checks passed. A separate
silent [normal-build smoke test](../emulator-session-lock-smoke/after.png)
reached playback completion; its sampled crash buffer was empty. The normal
APK passed staged-asset, ZIP and v2 signature checks (SHA-256
`e74cfe89b4048014c1da62ec224a335e1bc4ce125f0befc44e12ddb490ac84c0`),
was installed on the dozing Moto without clearing data, and the installed hash
matched. It was not launched there.

This separates the output-session guard from the voice-model guard and lets
cancelled waiters exit. The current playback still holds the voice model for
the full session, so cached audio cannot yet start while another inference
owns that lock. The test does not establish audible continuity, all replacement
races, Android AudioTrack behavior under load, or physical-phone performance.
