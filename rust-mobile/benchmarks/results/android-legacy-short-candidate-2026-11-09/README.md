# Older Android short-stream recovery: unwired candidate

The earlier [API 30 experiment](../android-legacy-short-2026-11-09/) observed a playback head advance after a short buffered stream was resized and restarted. It did not establish audible output, vendor-device behavior, or race safety. The new `LegacyShortStreamCandidate` is a **debug-source-only, unwired experiment**, not a production fix. It requires an explicit `enabled=true` argument; no application code calls it.

The candidate checks the current track and cancellation, takes the existing `AudioPlaybackControl` lock to serialize against user pause and resume, rejects unexpected buffer-size clamps after attempting to restore the original size, and checks track and cancellation around pause/play. If cancellation is observed after `play`, it makes a best-effort pause. A failed platform call is surfaced to a prospective caller, which would need to stop and clean up output. The algorithm inserts no samples, but this host test does not prove Android preserves every queued sample during resize.

Host tests exercise disabled mode, a successful operation sequence, ordinary and invalid head values, a clamped buffer, a paused session, a replaced or cancelled track, user pause serialized with the candidate, cancellation while a simulated play call is blocked, and a platform exception. The cancellation signal itself does not take the playback-control lock. These tests do **not** prove atomic audible cancellation: an interrupt can arrive after the last check, and already committed audio cannot be recalled. User pause can also wait behind a slow platform call while this candidate holds the control lock. Focus-loss ordering, actual track replacement, route changes, buffer clamping, Android 8–11 devices, audible loss/duplication and timing need device tests before any production integration.

From `rust-mobile/apps/android`, run the host tests with a local JDK:

```sh
mkdir -p /tmp/narrator-legacy-candidate-test
javac -d /tmp/narrator-legacy-candidate-test \
  gradle/app/src/main/java/dev/gpui/mobile/AudioPlaybackControl.java \
  gradle/app/src/debug/java/dev/gpui/mobile/LegacyShortStreamCandidate.java \
  gradle/app/src/test/java/dev/gpui/mobile/LegacyShortStreamCandidateTest.java
java -cp /tmp/narrator-legacy-candidate-test dev.gpui.mobile.LegacyShortStreamCandidateTest
```

[Source hashes](source-sha256.txt) were recorded after the run. No Android device, model, app state or APK was changed for this host-only test.
