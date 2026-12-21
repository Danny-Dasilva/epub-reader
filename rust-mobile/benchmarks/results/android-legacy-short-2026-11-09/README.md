# Android 11 short-stream controls

An isolated API 30 x86-64 emulator with no hardware acceleration and audio disabled ran synthetic, shell-owned `AudioTrack` controls. The mono float, 24 kHz streaming tracks used the app's buffer-size formula. Each case used a new process and track; there was one run per case. The audio policy service was registered, but `sys.boot_completed` was still unset when the controls began. These are playback-head observations, not audible-output or complete-app measurements.

| Control | Queued | Effective buffer after change | Head before | Head after |
| --- | ---: | ---: | ---: | ---: |
| Full buffer | 12,000 frames | 12,000 frames | 12,000 | 12,000 |
| Short buffer, then resize | 1,000 frames | 1,000 frames | 0 | 0 |
| Short buffer, resize, pause and play | 1,000 frames | 1,000 frames | 0 | 1,000 |

The observed full-buffer control establishes that this emulator could advance its head. On this emulator, resize alone did not advance it within the probe's 2.5-second post-resize wait; a pause/play after resizing did. The final case is an experimental candidate, **not a production recommendation**: concurrent user pause, focus loss, cancellation, route changes, stale-track fencing, actual acoustic output and APIs 26–29 need explicit tests. Android's public `setBufferSizeInFrames` contract allows an implementation to adjust the requested size; it does not guarantee this behavior on vendor devices. See the [Android 11 AOSP AudioTrack](https://raw.githubusercontent.com/aosp-mirror/platform_frameworks_base/android-11.0.0_r1/media/java/android/media/AudioTrack.java).

The initial larger probe separately saw `stop()` return a zero playback head and no timestamp. Since [Android 11 resets the playback head on stop](https://raw.githubusercontent.com/aosp-mirror/platform_frameworks_base/android-11.0.0_r1/media/java/android/media/AudioTrack.java), that result is not evidence that queued sound was or was not audible. An attempted second run of that probe coincided with an emulator exit 134 and was discarded; the table uses the later independent controls after one isolated AVD restart.

Image source: Google's official [`x86_64-30_r16.zip`](https://dl.google.com/android/repository/sys-img/google_apis/x86_64-30_r16.zip), 1,438,186,618 bytes, SHA-1 `6ae21030eaadc041078444d3798e4b399f3e787d`, matching the downloaded SDK repository metadata. The temporary AVD used emulator 37.2.13, API 30, 2 GiB RAM, `-accel off`, `-no-audio`, `-no-snapshot`, no window, and a software graphics backend. The system image and AVD were isolated under `/tmp`, on ADB port 5592; existing SDK images and the separate API 35 AVD were untouched.

The three temporary shell-owned DEX files were removed, `adb -s emulator-5592 emu kill` returned success, and the emulator process subsequently exited with code 139 while shutting down; its isolated AVD/image directory was then removed. This shutdown failure does not affect the completed process outputs above, but it further limits confidence in emulator stability.

The [original source](original/LegacyControl.java) used for full and resize cases has SHA-256 `df6bad94aaf29a90337fed75148bb3c8131fd4ce573125531e63524ba1b8353c`; its DEX hash was `cbb507100a6e31c113fa235bca37e38f86df2c5d9cb50e5a87237de4a12f697d`. The [replay source](replay/LegacyControl.java) adds the pause/play branch; its SHA-256 is `093122fdab804d4e55ac9458433b34636932343673607f98309a27e2c64627a3` and DEX hash was `779c2126daeb3c022bc6b5c2f6476048a6fdc3a4f0f6fe978539e7ff56623f9a`. DEX hashes were recorded locally; SDK and compiler/toolchain binaries were not independently hashed.

To rebuild a control on a provisioned API 30 emulator from the repository root, choose `original` or `replay` as `case_dir`, then run:

```sh
sdk=/path/to/android-sdk
case_dir=rust-mobile/benchmarks/results/android-legacy-short-2026-11-09/original
mkdir -p /tmp/legacy-control/classes /tmp/legacy-control/dex
javac --release 8 -cp "$sdk/platforms/android-36/android.jar" -d /tmp/legacy-control/classes "$case_dir/LegacyControl.java"
"$sdk/build-tools/35.0.0/d8" --min-api 26 --output /tmp/legacy-control/dex /tmp/legacy-control/classes/dev/gpui/mobile/LegacyControl.class
"$sdk/platform-tools/adb" -s emulator-5592 push /tmp/legacy-control/dex/classes.dex /data/local/tmp/legacy-control.dex
"$sdk/platform-tools/adb" -s emulator-5592 shell CLASSPATH=/data/local/tmp/legacy-control.dex app_process /system/bin dev.gpui.mobile.LegacyControl full
"$sdk/platform-tools/adb" -s emulator-5592 shell CLASSPATH=/data/local/tmp/legacy-control.dex app_process /system/bin dev.gpui.mobile.LegacyControl resize
```

Use the `replay` source and replace the final argument with `replay` for the third case. Remove the temporary device DEX afterward. These commands create only a shell-owned synthetic track; they do not access the reader library.
