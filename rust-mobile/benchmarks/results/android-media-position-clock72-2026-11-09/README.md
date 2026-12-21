# MediaSession position during a forced pre-output hold

The pinned Media3 1.11.1 `SimpleBasePlayer.State` implementation turns the
scalar `setContentPositionMs(long)` into an extrapolating supplier when the
player is ready and playing. The app reported playing before the voice had
produced output, so this extrapolated during model loading and underruns. In
the earlier [host recreation log](../android-host72-nodialog-recreate-2026-11-09/logcat.txt),
the session position rose almost exactly with elapsed time from 2 ms at
44234 ms to 42064 ms at 86296 ms; pausing later reported 20864 ms. The
scalar-overload behavior and log strongly support extrapolation as the cause
of that backward correction; the old run did not record simultaneous
AudioTrack positions, so it does not prove the exact contribution of every
source of delay.

The production Java player now uses Media3's dynamic supplier overload. A
per-job supplier reads the cached, submitted-frame-bounded position; it never
calls AudioTrack or JNI on the Media3 thread. It excludes the previous job's
track, verifies track identity around the read, and retains its last confirmed
value if the track is absent or the sample goes backward. A new playback job
gets a fresh supplier. Android/legacy session consumers can still extrapolate
between session updates; this change does not measure speaker or Bluetooth
latency, or guarantee perfect synchronization.

For one synthetic integration check, a **test-only APK** inserted the
[30-second hold](diagnostic-audio.patch) at the Java output-start call. It
otherwise used the current Java supplier and the previously built normal Rust
library from `/tmp/narrator-current70`; it is not a release APK and does not
include all newer shared Rust changes. A fresh private API 35 x86-64 emulator
ran ARM64 code under translation and SwiftShader, with audio disabled. The
installed APK and synthetic fixture hashes matched, and all 391 Leokani/eSpeak
files matched their host manifests. Both real-space reservations succeeded.

While the hold was active, the reader's session was PLAYING at position 0 ms
in [the first snapshot](media-hold-1.txt), updated at 50352 ms elapsed time,
and still PLAYING at position 0 ms in [the second](media-hold-2.txt), updated
at 59360 ms. After the Pause tap it was [PAUSED at 0 ms](media-paused.txt).
The app PID was 2542 throughout. This demonstrates the media-session state
did not advance in this one 9.008-second pre-output interval; it does not test
normal audible playback, underruns, recreation, physical Android devices, or
presentation-clock accuracy. The [log](logcat.txt), [hashes](hashes.txt),
[host](host-model.sha256) and [guest](guest-model.sha256) model manifests,
and [runner](run.py) are retained. Private emulator, ADB and display resources
were removed. No device or previous emulator was touched.

`MediaPositionSupplierTest` passed on the host for old-track exclusion,
stalled and backward samples, teardown, track replacement during a read and
fresh-job reset. The pinned Media3 `State.Builder` dynamic-supplier test also
passed with the actual Media3 jar and a host stub of Android's
`SparseBooleanArray`; Android Java compilation passed against the pinned SDK
and dependencies. [Source and APK hashes](source-hashes.sha256) record the
selected inputs, not a full hermetic build. The test-only APK remains under
`/tmp/narrator-clock72` and can be removed by the system.
