# Android position revision fence, 2026-11-09

`positionFrames()` could sample an output position while pause or resume changes playback state, then commit that sample to the monotonic presented-frame clock after the transition. The change fences the commit against the sampled playback-control revision. A stale sample preserves the last confirmed frame. The revision fence is separate from the control monitor, so it does not wait for a platform pause call that holds that monitor.

This addresses a possible race; it is not a reproduced device regression. The deterministic host test models a sample overlapping pause and resume, verifies that its stale value does not enter the clock, checks fresh and monotonic updates, and verifies that position commits do not wait for a deliberately stalled platform pause.

From the `rust-mobile` directory, the following commands compiled the changed Java sources against Android API 36, existing compiled app helpers, and a temporary stub for the playback service. They ran both host tests successfully. All new compilation output went to `/tmp`.

```sh
mkdir -p /tmp/reader-audio31-tests/stub/dev/gpui/mobile
printf '%s\n' 'package dev.gpui.mobile; public final class NarratorPlaybackService { static void focusLost(long generation) {} }' > /tmp/reader-audio31-tests/stub/dev/gpui/mobile/NarratorPlaybackService.java
javac -d /tmp/reader-audio31-tests /tmp/reader-audio31-tests/stub/dev/gpui/mobile/NarratorPlaybackService.java
javac -cp /tmp/reader-audio31-tests:/home/danny/Documents/personal/assistant/apps/client/.android-sdk/platforms/android-36/android.jar:apps/android/gradle/app/build/intermediates/javac/debug/compileDebugJavaWithJavac/classes -d /tmp/reader-audio31-tests apps/android/gradle/app/src/main/java/dev/gpui/mobile/AudioPlaybackControl.java apps/android/gradle/app/src/main/java/dev/gpui/mobile/PresentedFrameClock.java apps/android/gradle/app/src/main/java/dev/gpui/mobile/NarratorAudio.java apps/android/gradle/app/src/test/java/dev/gpui/mobile/AudioPlaybackControlTest.java apps/android/gradle/app/src/test/java/dev/gpui/mobile/PresentedFrameClockTest.java
java -cp /tmp/reader-audio31-tests dev.gpui.mobile.AudioPlaybackControlTest
java -cp /tmp/reader-audio31-tests dev.gpui.mobile.PresentedFrameClockTest
```

No new APK was built or installed, and no device validation was performed. These checks do not establish physical output latency, Bluetooth behavior, audio continuity, or word-highlight accuracy.

An independent follow-up added checks that a denied resume preserves the paused
revision and accepts a current paused-position sample, and that resetting the
session rejects an outstanding sample from the preceding revision. Both host
tests passed with the pure-Java sources compiled into
`/tmp/narrator-audio-control-test-32`; `AudioPlaybackControlTest` also passed
20 consecutive runs. The production lock order was reviewed separately; this
does not prove scheduling behavior or timing on an Android device.

## Isolated APK build

A subsequent clean Gradle project copy under `/tmp/narrator-apk32/gradle`
assembled successfully offline using the existing `/tmp/narrator-gradle`
cache and Android SDK 36. The candidate APK SHA-256 is
`744e5a09d83e5f3b28808968f3a0d5b932740052a75ece520cf826ef8ec35907`.
`verify-android-apk.sh` verified its staged native and voice assets and Arabic
font. This candidate includes the Java revision fence but uses the previously
staged `libnarrator_android.so`; it is not a current-source Rust rebuild. No
APK was installed, and the original workspace APK remained unchanged. No
running emulator or attached device was available during this build.

The isolated candidate was subsequently rebuilt from current normal-feature
Rust source with `cargo +1.97.1 build --locked --offline --release --target
aarch64-linux-android` and NDK 27.1.12297006, stripped with that NDK's
`llvm-strip --strip-unneeded`, and repackaged with the same offline Gradle
project. This replaces the earlier candidate at the temporary APK path. The
current APK SHA-256 is
`87efa0aeba46869db0323d6cb7da1fd363cc4405b7a385804b7280a4e4cb647e`;
the packaged narrator library SHA-256 is
`24bda609008bdb95224767c90b7606f696aad6404454708ebe87d9a51982ea10`.
The asset verifier passed and the packaged narrator library hash matched the
newly compiled library. The original workspace APK remains SHA-256
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`.
This is a build and packaging check only; it was not installed or run.
