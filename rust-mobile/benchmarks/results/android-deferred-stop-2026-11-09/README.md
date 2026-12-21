# Stop during deferred Phonon alignment

An assertion-enabled, **test-only** APK added [log markers](audio-instrumentation.patch)
around the experimental deferred worker's CTC call and publication decision.
The Android code was copied to a private source directory before instrumentation;
production source was not changed by this probe. The worker's normal session
flags, queue and timeline were not replaced. Asset verification passed for the
APK. The [hashes](hashes.sha256) record the APK, library, instrumented source,
fixture and result; source hashes alone do not prove a hermetic build.

On one fresh private API 35 x86-64 emulator using ARM64 translation and
**disabled audio**, the [successful run](attempt6/) imported the same 39-repeat
numeric fixture and verified the installed APK and all six Phonon/unsigned CTC
model files against host hashes. Real 1.5 GiB preboot and 1 GiB postboot
reservations succeeded. The private AVD, ADB server and display were removed.

The [markers](attempt6/markers.txt) show the loaded worker entering alignment
on 954,240 synthesized frames. The benchmark recorded the first AudioTrack
write attempt. Before Stop, Android's [media-session dump](attempt6/session-before.txt)
identified the reader as the active media-button session in `PLAYING` state.
The runner then dispatched `cmd media_session dispatch stop`, without starting
instrumentation in the reader process. On return from the CTC call, the worker
reported `alive=false`, `allowed=false`, and `published=0`. The same app PID,
3465, was observed before and after; the [post-Stop session dump](attempt6/session-after.txt)
no longer listed the reader as the media-button session. This is evidence for
one Stop/worker overlap, not a measurement of Stop-to-silence latency.

This run did not test seek, a replacement playback job, a second busy-worker
request, complete uncancelled playback, output-route latency, actual audible
speech, word-boundary accuracy, or physical Android performance. The fixture is
repetitive and diagnostic log statements can perturb scheduling. It does not
make the experimental alignment suitable as a default. The [benchmark result](attempt6/benchmark.json),
[streamed log](attempt6/logcat-live.txt), [runner](run-emulator6.py), model
manifests and session dumps are retained.

Earlier attempts are retained because they demonstrate test-harness limits.
The initial run's [benchmark output](benchmark.json) reported an offline ADB
device; [attempt 3](attempt3/benchmark.json) failed during a capability
broadcast. Attempt 4 reached alignment but used a Media3 instrumentation test;
the original reader PID was absent after that test finished, so worker return
could not be observed. In [attempt 5](attempt5/logcat-live.txt), explicit PID
checks showed the worker in PID 3379 and the instrumentation controller in PID
4322. That instrumentation result does not test Stop against the original
worker. The successful run avoids that controller path entirely.
