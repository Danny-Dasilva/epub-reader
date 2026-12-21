# Playback-speed feasibility work

This is an offline sleep-budget prototype and an isolated debug-only Android
AudioTrack probe, not an Android playback-speed feature. Normal reader playback
and its settings are unchanged.
Run the arithmetic tests with:

```sh
rustc +1.97.1 --edition 2021 --test rust-mobile/benchmarks/playback-speed/sleep_budget.rs -o /tmp/narrator-speed-budget
/tmp/narrator-speed-budget
```

For Android, investigate `AudioTrack.setPlaybackParams` with `pitch = 1`, the
chosen speed, and `AUDIO_FALLBACK_MODE_FAIL`; Android documents that unit pitch
requests pitch-preserving time stretching, while the fail mode rejects an
unsupported combination instead of muting it. Android may reject the change,
and its streaming buffer must be strictly larger than speed times the minimum
buffer for speeds above one. See [PlaybackParams](https://developer.android.com/reference/android/media/PlaybackParams)
and [AudioTrack](https://developer.android.com/reference/android/media/AudioTrack#setPlaybackParams(android.media.PlaybackParams)).
The current app's buffer is sized for the existing normal-speed path and has
not been validated at higher rates. Never silently claim a speed change was
applied if Android rejected it.

The production word timeline is keyed by generated source samples. Android
documents playback positions in frames, but these documents do not establish
the exact source-frame/acoustic correspondence across every device, time
stretch, output route, or speed transition. The existing clock clamps positions
to submitted source frames and uses Android timestamps when available. Do not
multiply its frame position by speed without demonstrating the correct mapping.
In particular, a submitted-frame clamp could hide an incompatible clock or
make drain behavior appear valid when it is not. Position, drain, pause, seeks,
route changes and stale session callbacks all need tests with real output.

The existing sleep timer counts source frames at the nominal sample rate. If
source-frame positions advance at twice the normal rate, a 15-minute timer
would consume its budget in roughly 7.5 minutes. `sleep_budget.rs` explores
exact integer accounting for six rational speeds: for a source-frame interval
at speed `p/q`, elapsed playback time is `frames * q / (sample_rate * p)`.
It handles pause by consuming no unchanged frames, rejects regressions, and
resets the source counter at a navigation epoch while preserving the budget.
These claims depend on the clock actually reporting corresponding source-frame
progress and on sampling the speed-change boundary at the correct applied
speed. An ambiguous or missed boundary must not be reconstructed by guessing;
production design still needs synchronization, acknowledgement, race handling,
overflow/error policy and integration with the existing timer and service.
The prototype does not verify hardware time stretching or audio accuracy.

The debug APK's permission-gated benchmark receiver accepts `speed_probe` with
a unique run ID and a speed of `0.5`, `1.0`, `1.5`, or `2.0`. It creates an
independent streaming track, writes three seconds of known quiet tone and
periodic pulses, reads back speed/pitch/fallback mode, samples head and
timestamps, pauses for 250 ms, resumes, and waits for the head to reach the
submitted-frame count with a 20-second timeout. `speed_probe_sample` and
`speed_probe_result` JSON records use the `NarratorBench` logcat tag. This
probe plays audio and does not request audio focus; run it only on an idle
dedicated test device with no other playback or new playback commands. It
rejects a service already active or another probe, but the idle check is a
snapshot and does not prevent a user starting playback afterward. It is
excluded from release builds.

An optional `--es next_speed 2.0` requests a live transition after the observed
head passes 6,000 frames. The result records snapshots immediately before the
setter and after successful parameter readback, including the reported speed,
pitch, fallback mode, head and timestamp. A rejected call or mismatched
readback returns an error. These snapshots bound a Java API call; they do not
identify the exact source frame or audible instant of the speed transition,
and do not provide an app-level acknowledgement or sleep-timer boundary.

Build the debug APK after preserving any existing APK and staged JNI, install
it on the test device, and run for example:

```sh
adb -s DEVICE shell am broadcast -a app.narrator.reader.BENCHMARK \
  -n app.narrator.reader/dev.gpui.mobile.NarratorBenchmark \
  --es run_id 01234567-89ab-cdef-0123-456789abcdef \
  --es command speed_probe --es speed 1.5
adb -s DEVICE logcat -d -v raw -s NarratorBench:I '*:S'
```

Filter the log by the run ID. Restore the previous installed APK, staged JNI,
and any test settings afterward. [Initial emulator results](../results/android-speed-probe-2026-11-08/README.md)
demonstrate the event format, not sound quality or physical-device behavior.
The probe's head-based drain is diagnostic; it is not evidence of the final
sample reaching a listener. It does not test the app's seek and sleep integration.

Before enabling an Android speed control, test on representative lower- and
higher-tier phones at least at 0.5×, 1×, 1.5× and 2×, separately for speaker,
wired and Bluetooth routes. Capture the exact known source PCM and source
markers; record monotonic time, applied speed and parameter rejection,
submitted frames, timestamp and playback head, pauses, route changes, drain
and underruns. Capture the actual output acoustically or through a suitable
loopback and align markers independently. Verify pitch, sentence seams,
first-audible latency, highlight error and drift, pause/resume, rapid rate
changes, navigation, and 15/30-minute sleep behavior. Run interleaved repeated
trials, include sustained thermal/battery measurements, and retain failed and
unsupported cases. A controlled device result is needed before any speed is
presented as reliable to users.
