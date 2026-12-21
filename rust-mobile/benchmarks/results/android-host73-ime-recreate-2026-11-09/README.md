# Pinned actor host: composing text across Activity recreation

On a fresh private API 35 x86-64 emulator with ARM64 translation, SwiftShader,
and audio disabled, the pinned host71 actor-prototype APK composed `lan` in
the search field, requested Activity recreation in the same UI turn, injected
a late `POISON` callback through the old Activity, and committed `tern` via
the replacement. The [search field screenshot](ime62-text.png) shows `lantern`;
after Enter, the [results screenshot](ime62-results.png) shows 24 matches.
The [instrumentation output](instrumentation.txt) reports completion. Logcat
records release and reattachment of the surface on PID 2758, render thread
2940. This repeats the older [actor63 smoke](../android-host63-actor-smoke-2026-11-09/README.md)
against the newer pinned prototype APK, which includes subsequent prototype
lifecycle and resize changes.

This deliberately injects a stale callback; it is not a real delayed keyboard
callback, and it does not establish that the initial composition was still
queued at the handoff. It does not cover accepted edits across focus A→B,
asynchronous acknowledgment, multiwindow, active audio service recreation,
GPU/compositor retirement, physical devices, or audible playback. The
prototype still contains process-wide fail-stop paths. The production
NativeActivity relaunch failure remains unresolved.

The installed APK matched SHA-256
`59025e165ba331a890776596c8e70a2a5d9439f3e76d04bb9d04717a14f73175`;
the [host71 build report](../android-host71-recreate-2026-11-09/README.md)
records its selected source hashes, which do not cover every dependency and
predate later shared-source changes. The test instrumentation APK matched
`87996eb15556f16de1694ccdaf69434a05b4ad1814d08b634739665964fdc275`.
The synthetic fixture and library hashes are in [hashes.txt](hashes.txt), and
the stored book hash was checked again after the run. The private emulator,
ADB server, display, and AVD were removed; real 1.5 GiB preboot and 1 GiB
postboot reservations succeeded. The [runner](run.py) specifies its private
ports and uses crash reporting disabled with a private crash database path;
fixed tap coordinates are specific to this emulator configuration.
