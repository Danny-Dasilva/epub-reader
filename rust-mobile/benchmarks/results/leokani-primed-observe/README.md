# Grouped Leokani playback observations

These are two **functional emulator** checks, not physical-phone performance,
audible-quality or acoustic-timing results. The benchmark-only APK enabled
`benchmark-leokani-primed-observe` (and therefore the primed candidate); its
SHA-256 was `7764fc8f8e35fb8c28cb338d194091f391a22f26b868eddb783c0ccc030a9d6e`.
The ARM64 library ran through translation on the isolated Android 15 x86-64
`reader-test` emulator with the host renderer and audio output disabled. The
synthetic [fixture](../../fixtures/leokani-primed-android.epub) has four
sentences within one paragraph.

The debug-only observation hook records the UI state accepted after the
AudioTrack position sample and playback-command/session checks, plus queued
segment and word ranges. It does **not** prove that the highlighted pixels
were rendered, that AudioTrack's frame estimate matches what a listener hears,
or that model-derived boundaries are acoustically correct. It adds locks, JSON
and JNI/logging work in the UI observation path and caps output at 128 UI
changes and 64 segment records, so these runs must not be used for performance
comparison. Short words may be skipped by the roughly 33 ms observation poll.

## Continuous playback

The grouped utterance covered sentence indices 2 and 3. Queued presented-frame
ranges were `34,200..102,600` and `102,600..163,200`, respectively; their
lengths reconstruct the reported 129,000-sample grouped waveform and its
68,400-sample model-derived transition. Seven active-word observations in
each sentence matched the queued chapter-relative UTF-8 source ranges and
word-frame intervals. The reader then completed playback. The pre-drain
AudioTrack diagnostic reported two underruns in this no-audio translated
emulator; this does not establish phone performance or audible artifacts.

[`run.json`](run.json) is the benchmark result and [`events.json`](events.json)
contains the synthetic run's numeric observation events. The observations
are sampled accepted UI state, not independent acoustic labels.

## Seek while the first grouped sentence is active

In a separate run, the emulator's next-sentence control was tapped while
sentence 2 had an active grouped-word observation. Session 1 was canceled and
session 2 started at sentence 3. The new session queued that sentence from
frame zero and produced a matching active-word observation at frame 9,795.
No old-session UI observation appeared after session 2 started in the captured
window. The test stopped collecting after the first matching new-session word;
it does not prove all later playback or physical-device cancellation behavior.
[`seek-run.json`](seek-run.json) and [`seek-events.json`](seek-events.json)
record that run and observation window.

Revalidate the recorded structural assertions with:

```sh
python3 rust-mobile/benchmarks/validate-primed-observations.py \
  rust-mobile/benchmarks/results/leokani-primed-observe/events.json \
  rust-mobile/benchmarks/results/leokani-primed-observe/seek-events.json
```

The observation binary was built from the source hashes in
[`source.sha256`](source.sha256). The shared `src/lib.rs` changed after that
build, so the current source tree alone is not an exact binary snapshot; the
temporary APK is `/tmp/narrator-leokani-primed-observe.apk`. The emulator's
original APK was reinstalled and verified byte-for-byte (SHA-256
`92ffe39cb45df24cfeeb5177c64b83c177bac525d6052e9bf3225095f029d848`); its
library tar stream compared equal before and after. The app was force-stopped
and reinstalled, so its earlier in-memory UI state was not preserved. The
host's staged normal JNI library and debug APK were restored before testing.

The feature is disabled in production, cannot be combined with
`benchmark-sentence-trace`, and does not validate listening quality. Compare
the [separate and primed WAVs](../primed-listening/README.md) by listening
before deciding whether grouping is worthwhile.
