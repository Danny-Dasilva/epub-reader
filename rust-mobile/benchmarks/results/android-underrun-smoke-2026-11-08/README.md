# Android underrun diagnostic smoke

On the Android 15 x86_64 emulator with ARM translation and audio disabled,
the instrumented `app-benchmark-underruns.apk` (SHA-256
`4e2294628a221d39fa4424a9911a6ab878a2d2d6aad98fc69aac342746daf5fa`)
opened `fixture.epub` (SHA-256
`03d42463f078892838381f1e64710cee7608fff31c52a56ba4554b4e80a2193f`)
and used Leokani. The first-output benchmark completed; its JSON is retained.
After that benchmark returned, logcat recorded this event for the same run:

```json
{"baseline":0,"end":0,"delta":0,"run_id":"8b86c271-ff79-4b84-82da-d838f5d0d07e","event":"output_underruns_before_drain","monotonic_ns":6123622345023}
```

This verifies that the diagnostic can report an Android AudioTrack count in
this environment. It does not validate physical output, audio continuity, or
the quality of sentence transitions. The event ends before final drain and
may include initial startup; see the benchmark README for the full limits.
The fixture was derived from `phonon-alphabetic.epub`, with each chapter's
XHTML replaced by a single short sentence for a bounded smoke run.

The later `app-benchmark-underrun-status.apk` (SHA-256
`8e504a7c7c6f32033e01f630274e05af3177e8c280016dc0fc00c2054143a2ec`)
adds status fields to this event. One run per voice, using the same fixture and
the new `--wait-for-underruns` harness option, reported a delta of 0 for
Leokani over 10.09 seconds and 5 for Phonon over 31.53 seconds from first
write attempt to the snapshot. Both reported a live session, no output failure
and no producer error at that instant. The raw results are in
`leokani-feed-status.json` and `phonon-feed-status.json`.

These are exploratory single emulator runs, not matched audio durations or
physical-device performance; different voice output and synthesis times make
the counts unsuitable for a quality ranking. A count is not gap duration and
the event precedes final drain. The emulator's audio output was disabled.

A subsequent single Phonon run used the same fixture with the opt-in
`benchmark-sentence-stage` build (APK SHA-256
`cb847b18cce435630b86eca386641655b696aa6e63a814701d0e3a25ce175b79`);
the `model_ready` event confirmed `sentence_stage: true`. It reported 5
underruns over 31.05 seconds before drain, with the same healthy session flags;
the raw result is `phonon-stage.json`. The earlier baseline reported 5 over
31.53 seconds. These single sequential runs have uncontrolled caches and host
load; equal counts do not establish equivalence or exclude improvements in
other sentences. Do not generalize them to phones, audible gaps, or battery.
The experimental stage is not enabled in the normal build.
