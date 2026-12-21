# Diagnostic elapsed-time sleep timer — Moto, 2026-11-11

`android-ui118` is an isolated debug APK built with `benchmark-short-sleep`, which enables the experimental active-time timer and explicitly labels its 5- and 10-second test presets. The normal app's 15/30-minute frame timer and temporary speed guard are unchanged. The diagnostic APK built with the actual Android dependencies, passed packaged asset verification, and was temporarily installed without clearing app data. Its SHA-256 and source/build manifests are retained under `apps/android-ui118/`. After the test, the non-diagnostic `android-ui115` APK was restored, and the pre-test 1.25× speed preference was restored.

The synthetic long fixture from `android-word-follow-2026-11-09/fixture.epub` ran locally with Leokani. Its benchmark controller was deliberately interrupted to permit UI interactions; `interrupted.json` is not a completed benchmark. Screenshots record these separate diagnostic observations:

- At 1.25×, `armed.png` shows the 5-second test timer armed and `after-seven.png` shows playback paused with the timer off after the scripted wait.
- `pause-case-armed.png`, `pause-case-paused.png`, `pause-case-waited.png`, and `pause-case-expired.png` show the timer remaining armed through a seven-second manual pause, then playback paused with the timer off after resume.
- `seek-case-armed.png`, `seek-case-handoff.png`, and `seek-case-expired.png` show the timer carried across a sentence seek and subsequently paused playback.
- `rate-case-changed.png` and `rate-case-expired.png` show a live change from 1.25× to 1.5× while the test timer was armed, followed by paused playback and the timer off.

The screenshots and coarse scripted waits support those observed outcomes, not millisecond expiry accuracy, audio quality, exhaustive race safety, or full parity. The experiment does not cover a timer expiring during prolonged model loading before the tracker starts, rapid repeated seek/start/stop, service death, focus loss, background sleep, multiple devices or routes, all speeds, or full-length 15/30-minute deadlines. The job-clock trace is retained as `trace.raw`. The known 16 KB native-library warning was dismissed for the test session only.
