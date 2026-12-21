# Normal APK playback, pause, and resume smoke

On 2026-11-09, a private API 35 x86-64 emulator ran the exact normal-feature
ARM64 debug APK from `/tmp/narrator-current73/gradle/app/build/outputs/apk/debug/app-debug.apk`
under translation and SwiftShader, with **audio disabled**. The installed APK
matched SHA-256 `8ec18cae7c2c9fa20a82a72263e3d53e756e8e6a2c5df5a73460e1371ab76abd`.
The synthetic parsed-book fixture and initial library matched their staged
hashes, as did all 391 app-private Leokani/eSpeak model and data files. The
[host](host-model.sha256) and [guest](guest-model.sha256) manifests, [APK and
fixture hashes](hashes.txt), and [runner](run.py) are retained. The process
remained PID 2621 throughout the observed sequence.

| Snapshot | MediaSession state | Position |
| --- | --- | ---: |
| [Playing 1](media-playing-1.txt) | PLAYING | 3,105 ms |
| [Playing 2](media-playing-2.txt) | PLAYING | 6,097 ms |
| [Paused 1](media-paused-1.txt) | PAUSED | 6,369 ms |
| [Paused 2](media-paused-2.txt) | PAUSED | 6,369 ms |
| [Resumed 1](media-resumed-1.txt) | PLAYING | 6,482 ms |
| [Resumed 2](media-resumed-2.txt) | PLAYING | 9,452 ms |

The first and second paused snapshots have the same MediaSession update time;
they show the session remained paused, not two independent audio-clock reads.
The synthetic library's saved sentence index advanced from 2 to 3, with the
updated state in [library-after.json](library-after.json). Screenshots show the
reader at each sampled stage. The test does not establish audible output,
word-boundary accuracy, natural transitions, output latency, playback to
completion, activity recreation, battery use, or physical-device performance.

An [earlier attempt](../android-normal74-playback-2026-11-09/) reached all six
snapshots but its unrestricted logcat command returned exit 255 before the
after-PID check. It is incomplete. The retry captured PID before/after first
and used filtered logcat, which exited successfully; no earlier artifact was
overwritten. Both runs used unique AVD, ADB and display resources, reserved
real 1.5 GiB preboot and 1 GiB postboot, and cleaned up only their own private
resources. Crash reporting was disabled and a private crash database path was
supplied; existing crash reports were not removed.
