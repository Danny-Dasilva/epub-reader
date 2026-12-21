# Deferred alignment across output drain

The assertion-enabled `benchmark-phonon-deferred-windowed` experiment used the
same flag to stop the sentence producer and to permit publication of deferred
alignment. The output loop clears the producer flag as soon as its queue closes,
then drains audio already written to AudioTrack. A worker finishing during that
drain could therefore discard valid future word intervals even though playback
had not finished. This was found by tracing source control flow, not by an
Android reproduction.

The experiment now uses a separate, session-local output lifetime. Normal
queue closure leaves it active while output drains; output failure, completion
of drain, dropping the owner, or the independent session cancellation fence
prevents later publication. No join of the nonpreemptible alignment worker was
added. This affects only the opt-in benchmark feature; ordinary app playback
remains unchanged. An in-progress ONNX call can still consume resources and
hold the process-wide worker permit until it returns.

Eight standalone tests cover the worker permit, stale registration and
release, future interval validation, an alignment worker completing after
queue close but before drain ends, cancellation, failure, and owner drop:

```sh
rustc +1.97.1 --edition=2024 --test rust-mobile/apps/android/src/deferred_align_gate.rs -o /tmp/narrator-deferred-lifetime77
/tmp/narrator-deferred-lifetime77
```

All eight passed. Offline locked Android ARM64 `cargo +1.97.1 check --profile
benchmark --features benchmark-phonon-deferred-windowed --target
aarch64-linux-android` and the default-feature release check also passed. The
benchmark check emitted existing unreachable/dead-code warnings; neither check
linked or ran an APK.

This is a simplified concurrency test, not a live AudioTrack integration or
proof of acoustic timing. A diagnostic Android run should explicitly record
queue closure, the output-head position, publication and drain completion on a
short final sentence, as well as output failure and navigation. Physical-device
timing, uninterrupted speech and independent word-boundary labels remain
unverified.

## Attempted Android integration

An assertion-enabled private diagnostic APK added the [test-only markers and
forced pause at queue closure](audio-instrumentation.patch); it is not the
normal app. The [fixture](fixture.epub) contains one synthetic heading. Both
attempts installed the exact staged APK, verified its hash and all six Phonon
and pinned unsigned CTC model files, and passed real 1.5 GiB preboot and 1 GiB
postboot storage checks. The second attempt additionally waited after staging
and passed three ADB shell preflights. Private AVDs, ADB servers and displays
were removed; earlier normal APKs and models were not modified.

Both benchmark controllers exited **before synthesis**, reporting `adb failed
(1): error: closed`; the exception text does not identify the exact ADB
subcommand. The second [streamed log](attempt2/logcat-live.txt) shows Activity
and GPU initialization but no synthesis, queue-close, or alignment markers.
The diagnostic therefore **did not exercise the drain-lifetime fix**. The
[first](attempt1/benchmark.json) and [second](attempt2/benchmark.json) failed
outputs and emulator logs are retained. Their failure does not establish a
reader or alignment bug, and it does not establish why ADB closed.

The [APK and fixture hashes](apk.sha256), [source manifest](sources-before.sha256)
and [verification](sources-verified.txt), plus the [first runner](run-emulator.py)
and [retry](run-emulator2.py), record the attempt. Shared crates and Android
vendor dependencies were symlinked into the private snapshot; selected hashes
matched after compilation but this is not a hermetic build. Both runners use
fixed temporary paths and private ports; inspect and adapt them before reuse.
