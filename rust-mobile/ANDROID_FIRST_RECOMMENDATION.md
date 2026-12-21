# Android-first architecture recommendation

Updated 2026-11-09. The goal is natural continuous narration and accurate, smooth word highlighting on Android, including low-end phones. Choose the interface stack by measuring those outcomes on devices; no framework here has been shown to be the fastest for this app.

## Recommendation

Keep the shared Rust EPUB, speech, alignment and timeline core. Continue the GPUI Android reader as an experimental candidate, but do not make a production commitment to its current NativeActivity host. In parallel, keep a thin native Android host as the practical fallback: Android owns the activity, lifecycle, input, accessibility, Media3 foreground service and audio output, while Rust owns book processing, inference, alignment, scheduling and playback state. Feed a reader view from an explicitly fenced playback snapshot; run synthesis and alignment off the UI thread. Use whichever reader surface wins the device tests, including a native text surface if it meets the visual goals more reliably. Share core behavior with the existing web and desktop prototypes; do not force a single renderer across platforms.

GPUI Kit [v0.6.2](https://github.com/longbridge/gpui-kit/releases) describes support for externally hosted Android and iOS applications and mobile touch controls. That is a reason to test it, not evidence of phone performance or that it fixes this project's host. The current Android experiment has a [demonstrated clear-task relaunch failure](benchmarks/results/android-activity-recreate-2026-11-09/README.md); a safe host must handle activity/surface destruction and recreation, text input and service reconnection without resetting the playback engine or hanging the GPU.

[Whisker](https://whisker.rs/docs/how-it-works) runs Rust layout and state with Android views, DOM on web and wgpu on desktop. It merits a small Android text/highlight benchmark, particularly for lifecycle and platform integration, but its host projection and text behavior must be measured for this reader. Its [CLI documentation](https://whisker.rs/docs/cli-reference) says the current desktop run target launches macOS; Windows and Linux launch shells are not exposed by that target. [Rune](https://github.com/anomalyco/rune) is pre-release and its [plan](https://github.com/anomalyco/rune/blob/dev/PLAN.md) places Android after desktop, web and iOS. Monitor it; do not use a planned Android target as the critical path. These are framework descriptions, not independent performance measurements.

## Audio and highlight design

1. Keep the playback service and output clock authoritative across UI recreation. Identify a book, playback session, output epoch and monotonically increasing request generation; reject late snapshots and session-start acknowledgments. Clear highlighting on stop, seek, disconnect or an unqualified output clock. Restart the timeline after a seek or output discontinuity.
2. Use a qualified estimate of presented audio position and the timing for that session to select the current word. Animate presentation on frame callbacks, but never advance the selected word solely from animation time. Measure the estimate against audible output; route changes and Bluetooth latency need separate testing.
3. Experiment with Leokani on constrained devices and Phonon plus CTC on capable devices. Leokani duration-derived timings and Phonon CTC estimates are hypotheses until independently annotated. The existing automatic model probe is a single-phrase observation, not proof of sustained performance.
4. Produce next-sentence audio ahead using a bounded queue. Evaluate background alignment separately from PCM delivery; handle late or failed alignment explicitly, with a safe sentence-level fallback rather than fabricated word timestamps. Preserve ordering and cancel stale work on navigation.
5. Tune sentence joins using representative text and blinded listening. Signal-level seam diagnostics can identify candidates but do not measure naturalness or establish that a pause is wrong.

## Promotion gates

- Fix the activity and service lifecycle; test repeated recreation, background/foreground, process and service death, stop, seek, route changes, focus loss, and stale callbacks. Verify the real UI clears or resumes the correct highlight.
- Label independently recorded word starts and ends for varied, held-out passages; report coverage, signed and absolute errors, tail errors and missed words for both voices. The [annotation kit](benchmarks/results/word-reference-2026-11-09-68/README.md) is ready, but currently has no human labels.
- Run blind sentence-transition listening against the existing app and compare recorded output, not just generated buffers. Include punctuation, long sentences, headings and difficult words.
- On representative low- and high-end physical Android phones, compare the existing app, GPUI candidate and any native/Whisker candidate under the same inputs. Record startup and time to audible speech, sustained underruns, highlight-to-audio error, frame-time distribution, memory, battery and thermal behavior for speaker and Bluetooth. Publish distributions, failures, model hashes and device details. Emulator and host measurements are not Android speedups or audible-quality evidence.
- Only promote desktop and web after separately verifying their audio clocks, inference, library migration, accessibility and reader behavior; keep their renderer decisions independent.

The current IPC and background-CTC prototypes are research steps, not production integrations. See the individual prototype READMEs for their test boundaries and limitations. Model redistribution also requires checking the [Leokani and Phonon licenses](README.md#speech-models).
