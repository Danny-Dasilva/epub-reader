# Android playback-clock polling review

The normal Android reader's UI watcher sleeps for 33 ms before a background
`position_frames()` sample, while the synthesis job's progress/sleep tracker
sleeps for 100 ms before its own sample. With an active AudioTrack each
successful unpaused sample currently calls `AudioTrack.getTimestamp()` and
reads the playback head. Their nominal combined rate is about 40 timestamp
requests per second, less when scheduling or the platform call delays a loop.
The 33 ms watcher also continues while paused, but the Java bridge skips the
`getTimestamp()` call when paused. The Java `positionMillis()` used by Media3
reads the already-confirmed frame and does not call AudioTrack. The drain path
reads the playback head, not the timestamp. Debug-only trace calls can add
samples.

Android's [AudioTrack documentation](https://developer.android.com/reference/android/media/AudioTrack#getTimestamp(android.media.AudioTimestamp))
recommends polling while establishing a stable clock and much less frequently
once stable, because frequent timestamp requests are inefficient and
short-term differences are not meaningful. The current implementation
intentionally avoids extrapolating its timestamp across a possible underrun,
and uses a playback-head fallback when timestamps are unavailable or in the
future. These observations do not measure either platform-call cost or actual
audio presentation accuracy.

One possible future experiment would let the 100 ms tracker reuse a recently
confirmed UI sample only for the same track and playback-control revision,
with a real sample when no sufficiently recent one exists. It must preserve
independent background operation and test track replacement, pause, route
changes, sleep timing, and cancellation. The UI/highlight path should remain
independent. An idealized simulation of exact 33 ms and 100 ms schedules with
a 20 ms freshness limit predicts about a 16% reduction in their combined
calls and up to 20 ms more tracker delay; scheduling jitter, idle UI, route
changes, JNI cost, CPU, power and actual phone behavior were not measured.
The simulation does not justify changing the production clock. No production
behavior was changed in this review.

The source loop itself has no foreground/background condition, and the
vendored GPUI platform lifecycle hook has no Android override in this tree.
Whether the foreground executor actually runs the watcher while an activity is
backgrounded depends on the host lifecycle and executor behavior; no
background wakeup measurement was made. The independent 100 ms tracker is
needed for background progress and sleep timer behavior, so dropping it or
assuming the UI watcher remains active would be unsafe.
