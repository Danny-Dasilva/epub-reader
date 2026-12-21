# Android external Stop and quick reopen checks

On 2026-11-08, the debug-instrumented `app-benchmark-stop-resume.apk` (SHA-256
`ab79e116d88b3a399ec4694ec1b2493c96d3301597055591fae634cf2d31e12e`) was
installed with `adb install -r --abi arm64-v8a` on the existing isolated
Android 15 x86_64 emulator, using ARM64 native translation, host rendering,
and no audio output. No app or emulator data was cleared.

The companion normal debug APK `app-debug-stop-resume.apk` has SHA-256
`c8a4a509253c80ea9d87f4baa114aed0a7aca296b979ab151c7ceefb4197a2ea`.
Both development APKs passed signature and packaged-asset checks. These runs
used only the instrumented benchmark APK.

The capability-aware benchmark completed one trial each for
[Leokani](leokani.json) on the sample EPUB and [Phonon](phonon.json) on the
alphabetic fixture. Phonon returned four structurally valid word ranges.
These checks do not establish that either voice was heard or that a range is
acoustically accurate.

For a MediaSession Stop smoke test, the [long synthetic fixture](../android-emulator-sleep-handoff/timer-long.epub)
(SHA-256 `e454f21d9e7ec8292961456c55a0b43bfbf79c1aa231152cbfde415c76e53eb9`)
ran with Leokani. The reader showed `Playing.` and `Pause` in
[before-stop.png](before-stop.png), with an active reader session listed by
`cmd media_session list-sessions`. After `cmd media_session dispatch stop`,
the reader showed `Playback stopped.` and `Play` in
[after-stop.png](after-stop.png). The [long-run events](long.json) and
[post-stop media-session dump](media-after-stop.txt) are retained. This is one
functional external media-key stop, not an audible-output or physical-phone test.

For a quick reopen check, the existing saved synthetic sample book initially
had chapter `ch3`, sentence index 2 (`This is the final chapter.`) in
[library-after-select.json](library-after-select.json). After reopening it,
tapping `Sentence ›`, returning to the library, and promptly reopening it,
[library-after-reopen.json](library-after-reopen.json) recorded chapter `ch3`,
index 3 (`It tests what happens at the end of a book.`). The
[reopened screen](reopened-after-selection.png) showed the same chapter. The
screen does not visibly identify the selected sentence, and the test did not
force a delayed disk write, so it establishes that the later selection was
persisted in this run, not that every scheduling race or exact restored
selection was independently observed. The synthetic book's saved progress was
subsequently advanced during a playback probe.

All emulator timing numbers in the raw JSON are functional observations, not
physical-device performance or listening-test results.
