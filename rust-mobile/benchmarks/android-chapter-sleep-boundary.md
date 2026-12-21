# Android chapter sleep: output boundary design

Current status: the submission fence is enabled in the default Android build.
The [default-build emulator test](results/emulator-default-boundary-fence/README.md)
exercised a chapter stop and resume without audio. Entries below describing an
opt-in or default-off build are historical, not the current configuration.

If the platform stops reporting pause state after acknowledging the pause,
the handoff now uses the existing warned fallback after 20 seconds without a
confirmed pause, instead of waiting forever. A continuously reported pause
has no time limit. Host predicate tests and an experimental Android release
check pass; this particular runtime failure has not been reproduced on a
device, and fallback can expose the next chapter while the true state is
unknown. It applies to the current default build.

The opt-in runtime now recognizes a newer chapter-timer revision while a
paused edit still holds the boundary. The first emulator run stalled on the
short tail after Resume; a later build retries an experimental remaining-frame
threshold adjustment and passed one silent rearm and one disarm sequence. See
`results/emulator-gate-rearm/README.md`. Rearms racing release, late arms,
audible output and physical-device behavior remain open; this is not ready for
default enablement.

An audio-disabled emulator subsequently observed a manual pause during the
drain, switched the timer off, and logged the next-chapter Begin only after
Resume; see `results/emulator-gate-manual-pause/README.md`. This covers one
observed-pause ordering, not an in-flight pause/edit race, rearm, audible
behavior or physical-device validation. The experiment remains default-off.

The prototype models timer job/epoch/revision identity, discovered boundaries,
one outstanding platform-write reservation, partial acceptance, presented
frames, pause acknowledgement, resume, cancellation and an explicit late-arm
state. Twelve host tests cover early holds, partial writes, an arm racing a
blocked write, late arming, stale edits, disarm/rearm, empty and final chapters,
and variable write sizes. An Android metadata check with
`experimental-chapter-sleep-gate` and `experimental-sky` passed. These tests
exercise the model only. The first runtime integration holds the next-chapter
Begin when a timer is already armed, waits for the previous submitted frame
boundary, requests the revision-qualified pause and retains the next Begin
until resume. It uses the existing short-stream startup-threshold helper and
falls back to the normal timer if the qualified clock stalls. It does not
intercept a timer armed after that Begin or connect per-write reservations
to Java's 10 ms write loop. A platform write can race an arm; any future
per-write integration must commit the actual accepted count. A few silent
emulator checks are in `results/emulator-chapter-fence/README.md`; they do not
validate audible output or justify enabling the experiment by default.

A subsequent timer-edit check found that changing the timer while held and
paused could publish next-chapter metadata before resume. The opt-in runtime
now keeps the handoff held while pause remains observable, with a bounded
fallback if the pause state is lost. An emulator reproduced the issue and
showed the corrected sequence in
`results/emulator-chapter-fence-races/README.md`. A later audio-disabled run
switched the timer off after the hold event and continued to completion; see
`results/emulator-gate-disarm/README.md`. This does not change the default timer
or establish audible accuracy.

For the opt-in build, paused chapter progress can now use the current session's
confirmed last-sentence completion. An audio-disabled emulator showed 100% at
the held boundary and less than 100% for a separate mid-sentence pause; see
`results/emulator-gate-progress/README.md`. This is not proof of acoustic
position or checkpoint persistence across process death.

A later opt-in checkpoint update saves a paused completion confirmed by the
session tracker and advances a new session past a completed chapter end when a
next spoken sentence exists. One audio-disabled forced-stop emulator check
retained 50% and displayed playback in chapter two after Resume; see
`results/emulator-gate-persist/README.md`. It does not prove audible repeat or
skip behavior or durability during an interrupted write.

A subsequent opt-in trace recorded the new session choosing chapter two's first
spoken sentence after the completed chapter-one checkpoint. The checkpoint also
retains confirmed completion on a periodic save after resume and skips saving on
a failed timeline lock. See `results/emulator-gate-resume-trace/README.md` for
the single audio-disabled run and its limitations.

## Current behavior and constraints

The Rust consumer in `apps/android/src/audio.rs` receives a `Begin` event containing the chapter and sentence before that sentence's PCM. Its `offset` records the cumulative sentence frames; the next chapter's first `Begin` therefore identifies the preceding chapter's end at that offset. The producer may queue up to eight seconds of 24 kHz PCM in its bounded channel, separately from its current synthesis buffer and `AudioTrack`. The consumer then submits PCM through Java's nonblocking write loop in at most 10 ms chunks. Once submitted, the consumer does not retain a replayable copy.

The Java `AudioTrack` is mono float PCM, configured with `max(minimum * 2, rate * 2)` bytes, which is at least 0.5 seconds of application buffer at the configured sample rate, plus any downstream buffering. The tracker samples position every 100 ms; the chapter timer expires after it observes a different chapter and requests pause asynchronously through the playback service. It can consequently play part of the next chapter. A segment in the Rust timeline is registered at `Begin`; registration is not proof that all its PCM has been accepted or played.

An arm request can arrive when the next chapter has already been submitted. A gate checked only at later writes cannot undo that submission. Android's `pause()` preserves unplayed queued samples. Ordinary `flush()` discards all queued, unpresented samples, potentially including the tail of the current chapter, and requires a stopped or paused streaming track. Restoring discarded content would require retained PCM and a dependable restart frame; timestamps are estimates and Android says their reported frame can already be presented **or committed to be presented**. Even a retained ring cannot retract sound already committed downstream. See the [AudioTrack API](https://developer.android.com/reference/android/media/AudioTrack).

API 37 introduces selective `flushWrittenFramesFromPosition`, with exact and best-effort modes, but its support query is specified for offload tracks; it must not be assumed available for this app's PCM track or older Android versions. Even where supported, exact flush can fail, and neither success nor a timestamp establishes what a listener has already heard. A callback-based backend can limit future samples supplied to the output path, but cannot recall a buffer already supplied. See [AudioTrack selective flush](https://developer.android.com/reference/android/media/AudioTrack#flushWrittenFramesFromPosition(long,%20int)) and the [AAudio callback guidance](https://developer.android.com/ndk/guides/audio/aaudio/aaudio#callback).

## Proposed experimental state machine

Identify every stream with its playback job and sleep epoch, and every timer edit with its revision. Define the chapter boundary `B` as the frame offset at the first next-chapter PCM, or the final PCM frame at end of book. Keep separate counters for generated, handed to the output API, and observed presentation; no one counter proves all three.

1. **Disarmed:** Stream normally, recording chapter boundaries and a bounded ring of PCM and metadata long enough for a chosen experiment. A ring alone provides no guarantee for a late arm.
2. **Armed, boundary unknown:** Record target chapter, job, epoch, revision and wait for its boundary to be discovered. Synchronize arm changes with each submission decision so a write cannot cross a newly established active boundary unnoticed. Split a write at `B` when necessary.
3. **Armed, boundary known and not crossed by submission:** Submit only frames below `B`; retain subsequent PCM and its original word/segment mapping. Continue playback until the pre-boundary data has drained, then post a revision- and job-fenced service pause and enter **paused at boundary**. The output path must actually stop supplying next-chapter samples while that control request is pending; an asynchronous pause alone is insufficient.
4. **Paused at boundary:** Preserve the first unsubmitted frame and timeline. An explicit resume clears the one-shot timer and submits retained data in order. A changed timer, stop, navigation, focus loss, output failure, or a new stream invalidates the old fence. Avoid holding state locks while waiting on the platform, service thread, or producer.
5. **Late arm:** If any frame at or beyond `B` is already submitted, explicitly record that the exact boundary cannot be guaranteed. For an initial experiment keep current best-effort behavior and report this outcome; do not silently call it exact. A separate rollback experiment would need pause/flush, retained PCM, a conservative restart policy, new timeline epoch, and device measurements of gaps and duplicates. If `B` is already past at activation, behavior must be specified rather than retroactively promised.

Final-chapter end, missing or empty chapters, and navigation across a chapter also need explicit handling. Timer revision, epoch and job checks must cover the delayed pause itself; stale requests must never pause a newer session. The timer must remain cancelable while waiting for a boundary or drain, and producer backpressure must be released on cancellation. This design does not claim sample-accurate audible output, including for early arms: platform buffering, route changes, and pause/drain behavior require measurement.

## Validation before promotion

Deterministic host tests for a feature-gated prototype should simulate variable-sized and partial writes, exact boundary splits, producer lookahead, a full output queue, and finite end-of-book draining. Cover arming before boundary discovery, after discovery but before submission, exactly at `B`, after partial or complete next-chapter submission, and after the boundary has been presented. Assert that early arms never submit post-boundary frames and that late arms produce the stated fallback rather than an exactness claim.

Exercise disarm and rearm at each transition; concurrent write/arm races; stale revisions and job epochs; manual pause/resume; focus loss; repeated navigation; cancellation while draining or the producer is blocked; output errors; and route changes. Verify retained PCM and word timings remain ordered on resume, without lost or duplicated logical frames. Bound and test ring memory separately from channel and device buffers. Include chapters without speakable sentences and the final chapter.

Then test instrumented builds on representative low- and higher-end Android devices and Android versions, with speaker, wired and Bluetooth routes, including background playback, load and thermal pressure. Capture actual rendered output using a calibrated loopback or external recording with identifiable boundary markers; distinguish application frame logs and timestamp estimates from audible results. Measure next-chapter leakage, missing/duplicated tail, resume gap, underruns, word highlight alignment, latency, memory and battery. Record timer activation relative to actual boundary, test repeated route changes and report distributions and failures. Promote only after the late-arm policy and measured outcomes are accepted.
