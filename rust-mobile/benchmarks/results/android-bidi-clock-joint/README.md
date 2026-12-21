# Joint bidi and audio-clock emulator checks

These observations use an isolated Android 15 x86_64 emulator running the ARM64
benchmark APK through native translation, with audio output disabled. They do
not measure physical-device performance, audible quality, acoustic word timing,
Bluetooth latency, or motion smoothness.

The initial benchmark candidate `app-benchmark-bidi-candidate.apk` had SHA-256
`34f579601b3a2f7b2681eeffc2522f19e9e964366d9c94181cd3903a94c43d6a`.
The [synthetic mixed-direction EPUB](mixed-bidi-fixture.epub) had SHA-256
`952dfe5118ece8d4980eacf7268f79e2bfe7fadeddcdbde8d87e30835c7cf3db`.
[Leokani](leokani.json) and [Phonon](phonon.json) imported and generated PCM.
Phonon's first heading produced one structurally valid word range. The
[mixed-direction screenshot](mixed-english-highlight.png) was captured during
actual Phonon playback of the separate English sentence and shows the English
word `lighthouse` highlighted while Arabic text appears in the same paragraph.
This is not a test of Arabic speech or an acoustic timing measurement.

## Playback interruption and a discovered delay

An initial coordinate-driven attempt paused and resumed the reader, then sent
eight rapid Next taps. Three seconds after the taps, the process remained alive
but its media session was absent and the UI showed
[Loading voice](first-attempt-loading.png). It later returned to PLAYING, but
the first attempt did not capture exact recovery time and was not treated as a
pass. The [bounded repeat](playback-stress.json) held the paused position at
7,706 ms, and the next pause after resume reported 9,746 ms. After eight rapid
taps, the media session was absent through approximately 15.2 seconds and
returned to PLAYING at 15.7 seconds. A paused nonzero output position was seen
at 21.5 seconds, but the test itself issued pause/resume while polling during
the last 5.8 seconds, so that is **not a clean recovery-latency measurement**.
The coordinate taps were not independently verified as eight selection
changes. The [filtered logs](pre-wait-fix-timeline.log) show the old audio
track stopping at 11:40:23.029 and a new foreground-service start at
11:40:39.057 on this emulator; they do not alone establish the cause.

Code inspection subsequently found canceled jobs waiting up to 15 seconds
for a service-start reply even when the service rejected the stale job. The
source was changed to make both start and result waits cancellation-aware; the
candidate above predates that change and cannot validate it. `emulator-stress.py`
is the test as run, with hard-coded private emulator serial and UI coordinates;
adapt it only for a disposable emulator, not a user's phone.

## Updated cancellation-aware build

The follow-up normal APK `app-debug-cancel-wait.apk` has SHA-256
`c995cb4671f2f422cf4e75458eeb29d33cfd6dbc69d833d3ac4bbe5ed16c8227`.
The benchmark APK `app-benchmark-cancel-wait.apk` has SHA-256
`e561166bdac45e72fee6d2dd489939e1f33367cbd1183be772e4c1338f3acb03`.
Both are debug-signed; signatures, packaged fonts, license notices, ONNX and
eSpeak assets passed verification. Their embedded native libraries matched the
respective Rust outputs, SHA-256 `99b4c022d2fd82cc459d191276762c056719fcc221704b229e2cd951dcfa214c`
for normal and `46308faffd02372f359593cc939281169ca2b611e7be83391f305425e2cd29a7`
for benchmark. Normal JNI and `app-debug.apk` staging were restored.

On the same isolated emulator, [Leokani](leokani-waitfix.json) and
[Phonon](phonon-waitfix.json) both completed import and synthesis. Phonon's
heading produced one structurally valid word range. The [updated screenshot](mixed-english-highlight-waitfix.png)
shows the actual Phonon-selected English word in the mixed-script paragraph.
It does not establish Arabic speech or acoustic timing accuracy.

An initial post-fix test repeatedly paused and resumed during recovery and
[timed out](waitfix-interfering-incomplete.json); this was an interfering test,
not evidence of either a working or broken recovery. A second test paused after
only three seconds of PLAYING and found zero presented frames
([incomplete result](waitfix-early-pause-incomplete.json)); reported MediaSession
position can be extrapolated while audio is not yet presented. In a third
[non-interfering run](waitfix-noninterfering.json), the session stayed PLAYING
for 10 seconds after eight coordinate taps and its final paused output position
was 906 ms. Taps were not individually confirmed, the no-audio emulator and
model workload differed between runs, and the polling methods changed, so the
old and new results are **not a controlled latency comparison**. The tested
commands are in [emulator-stress-postfix.py](emulator-stress-postfix.py).

The host workspace tests include five Android service-wait tests for startup,
post-start cancellation, timeouts and disconnects. Standalone Java tests cover
timestamp rollover, future timestamps, monotonicity, publication/start
cancellation, and a latch-controlled two-thread race. The latter was copied
into the test source tree after APK packaging; it is test-only and does not
alter the APK. Android Java compilation passed. The workspace was uncommitted;
the listed artifact hashes do not constitute a frozen-source attestation.

## Separate AudioTrack diagnostic

A separate temporary Android Activity ran [ScratchAudioTrackSmoke.java](ScratchAudioTrackSmoke.java)
with the actual `AudioStartGate` and `PresentedFrameClock` helpers. Its two
coordinated cancellation-at-publication/start checks reached completion, but
the one-shot streaming pause/resume portion failed on this no-audio emulator:
24,000 frames were accepted, the head advanced to 5,984 frames, and after
resume remained at 5,984 for one second even though the track reported playing.
The raw playback head and `AudioTimestamp` agreed. This scratch app did not
request the reader's audio focus or keep producing PCM, so the result does not
isolate the cause. The [captured diagnostic](scratch-resume-failure.txt)
records the values. The actual reader, in a separate test, reported 9,138 ms
paused and 27,215 ms at the subsequent pause after resume. Neither establishes
physical-device behavior.
