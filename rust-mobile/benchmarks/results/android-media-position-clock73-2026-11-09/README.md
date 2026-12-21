# MediaSession clock during playback, pause and resume

One private API 35 x86-64 emulator ran the ARM64 reader under translation and
SwiftShader with **audio disabled**. The test-only APK used the current Media3
Java supplier, with diagnostic logging added to sample its cached confirmed
position and then the raw 32-bit AudioTrack playback head. The previous
30-second artificial hold was removed. The APK used the earlier normal Rust
library from `narrator-current70` (SHA-256
`2559c52a9bd886dff4551e93b2a6488e73becfdef995b7912283167fe121b3c3`), so it
does not cover later native-source changes. [Source hashes](source-hashes.sha256)
were taken after the run and do not constitute a hermetic build record. The
[audio](diagnostic-audio.patch) and [supplier](diagnostic-supplier.patch)
patches are test-only and must not be shipped.

The synthetic parsed-book fixture started at sentence index 2. The installed
APK and fixture hashes matched their local copies; all 391 staged Leokani and
eSpeak files matched [host](host-model.sha256) and [guest](guest-model.sha256)
manifests. The APK SHA-256 was
`cd8a0c64a9b445e3eea7b776ad3b8c3eccacab7d2a1d7ba1937263f5e74458fd`.
The app PID remained 2351 throughout. The runner used private AVD, ADB server
and display resources, passed real 1.5 GiB preboot and 1 GiB postboot
allocations, and removed its private resources afterward.

| Observation | MediaSession | Cached/supplied ms | Raw head ms |
| --- | --- | ---: | ---: |
| [Playing 1](media-playing-1.txt) | PLAYING, 3060 ms | 3060 | 3150 |
| [Playing 2](media-playing-2.txt) | PLAYING, 6052 ms | 6052 | 6142 |
| [Paused 1](media-paused-1.txt) | PAUSED, 6845 ms | 6845 | 6936 |
| [Paused 2](media-paused-2.txt) | PAUSED, 6845 ms | no new logged sample | no new logged sample |
| [Resumed 1](media-resumed-1.txt) | PLAYING, 6958 ms | 6958 | 7004 |
| [Resumed 2](media-resumed-2.txt) | PLAYING, 9928 ms | 9928 | 10041 |

For each row with a logged sample, the supplier's candidate and returned
value matched the MediaSession update in the [full log](logcat.txt). The two
paused snapshots retained the same reported position; after resume the cached
position advanced. The raw head was read immediately after the cached value,
not atomically with it, and logging itself can affect timing. The raw head is
32-bit and this short test did not cross a wrap. The difference between raw
head and cached position is **not** a measurement of speaker latency or
highlight error. This single emulator run does not establish audible output,
underrun behavior, Bluetooth synchronization, a physical-phone result, or
that downstream media clients never extrapolate between updates.

[Runner](run.py), [fixture and APK hashes](hashes.txt), logcat, screenshots,
and media-session dumps are retained. The diagnostic APK is staged under
`/tmp/narrator-clock73`, which may be removed by the system.
