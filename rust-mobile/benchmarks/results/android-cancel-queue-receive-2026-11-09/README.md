# Android output cleanup while synthesis is pending

The Android output consumer previously waited on a blocking queue receive.
If a session was canceled while the producer was still in a slow model call
and had no event ready, that consumer could not reach its output/tracker
cleanup until the producer sent or closed the channel. The separate interrupt
request asynchronously calls `AudioTrack.stop()`, but releasing the track and
abandoning audio focus occur in the later cleanup path. The consumer now checks
for cancellation at most every 100 ms while waiting for a queue item. This
bounds that receive wait subject to thread scheduling; it does not cancel or
bound an in-progress model call, and the scoped producer still must finish
before the worker returns or another session can acquire its model lock. The
100 ms timeout can wake the consumer up to ten times per second while the
queue is empty; its energy and scheduling cost has not been measured on a phone.

The queue test keeps its sender live with no event, cancels the receiver, and
observes the existing non-draining output cleanup callback before dropping the
sender. Additional cases preserve FIFO metadata/PCM/error delivery, stop on
disconnection, and refuse queued PCM after cancellation. Existing host tests
also cover cancellation of a paused Java writer, cancellation during drain,
and cleanup on drain failure. These are deterministic host checks of control
flow, not Android device timing, audible continuity or proof that a blocked
platform cleanup call returns promptly.

Validation on the development host:

```sh
# From repository root.
rustc +1.97.1 --test rust-mobile/apps/android/src/pcm_queue.rs -o /tmp/narrator-pcm-41-test
/tmp/narrator-pcm-41-test  # 19 passed, including shared job-wait tests
mkdir -p /tmp/narrator-audio-41-java
javac -d /tmp/narrator-audio-41-java \
  rust-mobile/apps/android/gradle/app/src/main/java/dev/gpui/mobile/{PcmWriteLoop,AudioStallWatchdog,AudioDrainGate,AudioPlaybackControl,PresentedFrameClock}.java \
  rust-mobile/apps/android/gradle/app/src/test/java/dev/gpui/mobile/{PcmWriteLoopTest,AudioDrainGateTest,AudioPlaybackControlTest}.java
java -cp /tmp/narrator-audio-41-java dev.gpui.mobile.PcmWriteLoopTest
java -cp /tmp/narrator-audio-41-java dev.gpui.mobile.AudioDrainGateTest
java -cp /tmp/narrator-audio-41-java dev.gpui.mobile.AudioPlaybackControlTest
```

With Rust 1.97.1 and NDK 27.1.12297006, Android `cargo check --locked
--offline --profile benchmark --target aarch64-linux-android` passed both for
the default feature set and with `benchmark-sentence-tap,
benchmark-phonon-long-stream,benchmark-lazy-align`. The first attempted check
under `/tmp` failed due to user quota; the successful checks used the workspace
Cargo target. No APK was built or installed for this change, and no physical
device or emulator cancellation scenario was run.

## Current normal-feature APK

An isolated offline normal-feature ARM64 Rust release and Gradle debug APK
build completed after the checks above. Candidate:
`/tmp/narrator-cancel41-apk/gradle/app/build/outputs/apk/debug/app-debug.apk`,
SHA-256 `d361bc49d38730a399049fb0e5ff2a0b39e05957f2e0655baa6010dbf561e68b`.
The APK's `libnarrator_android.so` SHA-256 is
`da43f1c9bf05c40dcc74b961172e7c82bd5711d44b2369ebdbfa22db421c8af5`,
matching the freshly built and NDK-stripped isolated copy. The packaged asset
verifier passed. A 395-file selected Rust/manifest/Java/Gradle/XML source
manifest matched before and after compilation and packaging; the copied Java
source tree also matched. The manifest is not exhaustive dependency provenance.

The original staged workspace APK remained
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d` and its
JNI library remained `d5faf045a0b36832ccf945c2a1eae8cd37122d772fd970001f2a77b7f03a8afd`.
No emulator or physical device was used; this APK has not been installed or
run. The temporary APK may not persist.
