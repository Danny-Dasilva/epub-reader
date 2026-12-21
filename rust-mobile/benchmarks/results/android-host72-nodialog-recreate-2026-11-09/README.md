# Pinned actor-host active-service recreation, SwiftShader

One private API 35 x86-64 emulator with ARM64 translation, SwiftShader graphics
and audio disabled ran the isolated actor-host prototype APK from the earlier
[host71 build](../android-host71-recreate-2026-11-09/README.md) (SHA-256
`59025e165ba331a890776596c8e70a2a5d9439f3e76d04bb9d04717a14f73175`).
The installed APK, synthetic parsed-book fixture, and four app-private Phonon
files matched their host hashes before the test; model and book hashes were
checked again afterward. The 1.5 GiB preboot and 1 GiB postboot real-storage
reservations succeeded. No aligner model was installed.

The reader opened the synthetic book, and its foreground playback service and
MediaSession were active. A forced `am start -f 0x10008000` produced distinct
old and new Activity records in the [log](logcat.txt); the app PID remained
2335 and the same foreground service record remained present. The reader still
showed Pause after recreation. Tapping it changed the UI to Resume and the
MediaSession state to PAUSED; see [before](play-before.png), [after](play-after.png),
and [paused](play-paused.png). The reader's MediaSession snapshots reported
PLAYING at position 6014 ms before recreation and PLAYING at 24036 ms after.
The later PAUSED snapshot reported position 20864 ms. The reason for that
decrease is not established; these snapshots do not establish monotonic audio
presentation or uninterrupted audible output. Raw service and media dumps are
retained alongside the screenshots.

This is one software-rendered, audio-disabled emulator interleaving. It does
not prove physical-device behavior, GPU/compositor retirement, reliable IME
ordering, audible continuity, word-timing accuracy, or production-host safety.
The actor-host prototype still contains a process-wide failure policy on some
surface timeouts. The production NativeActivity relaunch failure remains open.
The pinned APK was built before subsequent shared-source changes: its earlier
source manifest no longer matches `reader-audio/src/alignment.rs`, so this run
must not be described as testing all current workspace source.

The earlier [private-state attempt](../android-host72-private-recreate-2026-11-09/README.md)
stalled while showing a crash-consent dialog despite private temporary/XDG
paths. This retry set a private `ANDROID_EMU_CRASH_REPORTING_DATABASE` and
`-crash-report-mode disabled`; the [emulator log](emulator.log) reports crash
reporting disabled and does not show the consent dialog. The evidence does not
isolate which setting changed behavior. The existing shared crash reports were
not removed. The private emulator, ADB server, display and AVD were cleaned.
The [runner](run.py) records provisioning and screenshot gates; its fixed tap
coordinates are specific to this test viewport.
