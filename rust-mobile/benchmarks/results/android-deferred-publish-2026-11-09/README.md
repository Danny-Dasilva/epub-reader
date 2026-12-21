# Deferred alignment publication after pause

On 2026-11-09 a private API 35 x86-64 Android emulator, running ARM64 code
through translation with **audio disabled**, exercised the same test-only APK
as the [Stop experiment](../android-deferred-stop-2026-11-09/README.md). Its
extra log markers surround the real deferred CTC call and publication
decision. The APK predates later shared-source edits and is not a production
build. The installed APK, synthetic fixture and all six Phonon and unsigned
CTC files matched their host hashes. The run reserved real 1.5 GiB before
boot and 1 GiB after boot, and removed only its private AVD, ADB server and
display after completion.

The synthetic 39-repetition numeric sentence produced 954,240 frames. After
the output-write attempt and loaded CTC entry, the runner waited three
seconds and dispatched MediaSession Pause. Android's [paused session
snapshot](attempt1/session-paused.txt) reports the reader as the active media
button session at position 3,196 ms. While paused, the worker returned with
39 merged intervals and logged `alive=true`, `allowed=true`, `published=37`.
The original app PID, 3393, remained the same. After MediaSession Play,
Android reported [PLAYING at 6,337 ms](attempt1/session-resumed.txt), and the
[screenshot](attempt1/resumed.png) shows a highlighted word with the
experimental timing warning. The worker markers are in [markers.txt](attempt1/markers.txt).

This is one deliberately paused, audio-disabled interleaving. It establishes
publication into the retained session and one visible highlight after resume,
not publication during uninterrupted playback, full playback completion,
audible output, word-boundary accuracy, speech naturalness, phone latency, or
physical-device behavior. The passage is highly repetitive, and neither the
model's 39 ranges nor the 37 published ranges were compared to independent
acoustic labels. Diagnostic logging and emulation affect scheduling.

[APK and fixture hashes](attempt1/apk-fixture.sha256), [host model hashes](attempt1/host-model.sha256),
[guest model hashes](attempt1/guest-model.sha256), [raw benchmark](attempt1/benchmark.json),
[streamed log](attempt1/logcat-live.txt), [session snapshots](attempt1/), and
the [private runner](run-emulator.py) retain the evidence. The exact APK hash
is `eb1e5763f1a09bc7e6564a568eaf044cb57bc795af64af40a07cb4880773fc8c`;
its test-only patch and source provenance are recorded with the Stop probe.
The runner uses fixed private ports and display and checks they are free;
its absolute temporary paths must be adapted for a fresh run.
