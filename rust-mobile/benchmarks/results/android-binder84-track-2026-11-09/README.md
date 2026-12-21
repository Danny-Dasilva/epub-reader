# Service-owned Leokani AudioTrack across renderer death

On 2026-11-09, a private API 35 x86-64 emulator with ARM64 translation,
SwiftShader and **audio disabled** ran the isolated [Binder84 diagnostic](../../../prototypes/android-binder84/README.md).
Its foreground media service loaded the shared Rust EPUB parser and
`SpeechCursor`, phonemized one synthetic sentence with eSpeak, and synthesized
75,000 finite, nonzero 24 kHz PCM frames with the Leokani model. Rust held the
bounded sentence buffer and a service-owned Java worker consumed it through
bounded JNI reads and submitted it to an `AudioTrack`.

The renderer process **terminated after synthesis completed**, while the
AudioTrack playback head was at 1,088 of 75,000 frames. The same foreground
service process (PID 2667) remained alive; a new renderer process reconnected.
The service reported all 75,000 frames written and its playback head reaching
75,000. Exact START replay did not duplicate the job, stale Stop was rejected
after Seek, and current Stop canceled the replacement. [Result](result.txt),
[logcat](logcat.txt), and [service dump after renderer death](service-after-death.txt)
retain the observations. Android head advancement is not proof that sound
reached a listener; audio was disabled and no audio route was captured.

The APK and extracted JNI library, fixture, model, configuration, eSpeak and
ONNX Runtime matched their local hashes, and all 383 extracted eSpeak voice-data
files matched the host manifest ([hashes](hashes.txt), [voice files](voice-data.sha256)).
Selected [source hashes](../../../prototypes/android-binder84/source-before-test.sha256)
matched after the test; the build is not hermetic and the source list does not
cover every dependency. The private emulator, ADB server, AVD and scratch were
removed. Real 1.5 GiB preboot and 1 GiB postboot allocations passed.

This is one deliberately bounded, synthetic single-sentence experiment, not
the reader or production playback service. It does not request audio focus,
implement pause, Bluetooth or route handling, word highlighting, durable
recovery, client leases or production model provisioning. The service parses
and extracts fixture assets synchronously; model loading and ONNX inference
cannot be preempted. The renderer died after synthesis, so in-flight inference
survival is untested. AudioTrack writes use a nonblocking API under a lock, but
platform calls can still stall; this does not establish prompt Stop or safe
cross-process lifecycle behavior. No real-phone performance, audible speech,
sentence transitions, acoustic word accuracy, battery, or GPU-retirement
claim follows from this test.
