# Android short-stream startup and drain probe

An API 35 x86-64 Android emulator (`emulator-5580`, SwiftShader) ran a temporary shell-owned process with a mono float AudioTrack configured like the app: 24 kHz, streaming mode, buffer bytes equal to the greater of twice Android's minimum and `rate * 2`. The process wrote 1,000 silent frames, waited 1.5 seconds, then called the app's actual `AudioShortStreamStart` and `AudioDrainGate` helpers. It printed:

```text
threshold=12000 submitted=1000 before=0 adjusted=1000 completed=true drain_ms=50
```

The head stayed at zero before adjustment. Lowering the start threshold to the exact submitted count let the drain complete. The AudioTrack was stopped and released, the shell process exited successfully, and its temporary device dex was removed. No reader app library, model, settings or APK was changed during this probe.

An earlier separate diagnostic on the same emulator set the threshold to one frame after the same short write: `sdk=35 minbytes=8768 capacity=12000 threshold=12000`, `written=1000 before=0`, `adjusted=1 after=1000`. That shell process's Android runtime stayed alive after the track was released; its command line was verified, the process was stopped, and the temporary dex was removed. The second probe uses `System.exit` after cleanup and exited normally.

The real app integration calls the helper only while draining on API 31 or newer, with a still-current, unpaused track, nonzero submitted frames, zero playback head and fewer frames than the reported threshold. It retries after resume. Normal streams retain the initial buffering; no PCM is inserted. Unit tests cover the helper and its interaction with the drain loop, including paused resume, stale/cancelled guard decisions and unchanged normal streams.

This is one silent synthetic emulator test, not an audible speech or actual-app integration test, not a timing benchmark, and not evidence about physical phones, Bluetooth, route changes or older Android. API 26–30 still use the previous drain path. The official [AudioTrack reference](https://developer.android.com/reference/android/media/AudioTrack#getStartThresholdInFrames()) documents that the initial streaming start threshold is the buffer capacity and provides the API 31 setter.

The exact probe source is [DrainProbe.java](DrainProbe.java). Source and DEX SHA-256 hashes captured after this run were:

```text
bd03804e6e1c3423cca591655b6a74033fbf3b3604399f2b5e784cfbabcd1637  DrainProbe.java
409e46f4d43bc6bd2b80f42ca72ca9c2d64bcf0690d0181507714f424753ff59  AudioShortStreamStart.java
d6189d2e3c259d1cc961fb3b5573730dacfafa7d2b50c509f4633d87a9932ce0  AudioDrainGate.java
bb4de1303240d9d1fb17c85d7f85c6306df5837d9e0d3615dadb4ca8bfd5f35d  AudioStallWatchdog.java
fd8cb534bd05ec1b5bd7fe08a5eec0aa68266a64cde6e69d21e5d4b4eb727082  classes.dex
```

To reproduce on an isolated API 31+ emulator with a local SDK, from the repository root:

```sh
sdk=/path/to/android-sdk
src=rust-mobile/apps/android/gradle/app/src/main/java/dev/gpui/mobile
tmp=$(mktemp -d)
mkdir -p "$tmp/classes" "$tmp/dex"
javac --release 8 -cp "$sdk/platforms/android-36/android.jar" -d "$tmp/classes" \
  "$src/AudioShortStreamStart.java" "$src/AudioDrainGate.java" "$src/AudioStallWatchdog.java" \
  rust-mobile/benchmarks/results/android-short-stream-2026-11-09/DrainProbe.java
"$sdk/build-tools/35.0.0/d8" --min-api 26 --output "$tmp/dex" "$tmp"/classes/dev/gpui/mobile/*.class
"$sdk/platform-tools/adb" -s emulator-5580 push "$tmp/dex/classes.dex" /data/local/tmp/narrator-drain-probe-26.dex
"$sdk/platform-tools/adb" -s emulator-5580 shell CLASSPATH=/data/local/tmp/narrator-drain-probe-26.dex app_process /system/bin dev.gpui.mobile.DrainProbe
"$sdk/platform-tools/adb" -s emulator-5580 shell rm /data/local/tmp/narrator-drain-probe-26.dex
rm -rf "$tmp"
```
