# Deferred Phonon alignment experiment

`benchmark-phonon-deferred-windowed` is an assertion-enabled Android benchmark
feature. It queues a fully synthesized sentence without waiting for alignment,
then attempts normal CTC through 20 seconds or the existing windowed CTC up to
60 seconds on a separate worker. This feature is not enabled in normal builds.
It still waits for the **complete sentence synthesis** before PCM queueing; it
is not first-chunk streaming. CPU contention during parallel model work may
negate its intended improvement and has not been measured.

The worker owns its aligner and is detached from the playback scope, so playback
completion and replacement do not join an in-progress model call. A global
one-worker permit prevents accumulating detached model jobs. While an old call
is still running, new jobs proceed with unavailable highlighting; an in-flight
ONNX call cannot be preempted and can continue using CPU/memory and hold this
permit indefinitely. The job buffer contains at most one sentence with a
60-second PCM limit and 512 KiB limits on transcript metadata and source text;
model tensors, Android buffering and total process memory are not bounded by
those limits.

A session-local single-job gate associates a sentence with its output frame
offset. A result is discarded if the session is cancelled, output has failed,
or its segment is no longer retained. Invalid or overlapping intervals are
rejected. Words that ended before the sampled playback frame are not inserted;
a missing or zero playback sample also prevents insertion. The present frame
can move after sampling and the output clock is an estimate. Segments begin with
an explicit pending or unavailable warning, and successful later publication
sets an experimental-timing warning. Estimates are not acoustic ground truth.
The timeline belongs to a playback session, which the reader replaces on seek.
No result from this experiment has been validated on Android, with human labels,
or by listening.

Five standalone `rustc --test` tests in `deferred_align_gate.rs` passed. They
exercise the gate, stale slot release, range filtering, cancellation while a
simulated nonpreemptible call is active, and a pruned or failed segment. These
are a simplified concurrency model; they do not test actual JNI, AudioTrack,
GPUI repaint, or races through the real queue. Offline locked Android ARM64
checks passed for the opt-in benchmark profile and the normal release profile.
The opt-in build emits one unreachable-code warning due to mutually exclusive
compile-time paths and dead-code warnings for unused helpers. Source hashes at
test time are in [source-hashes.sha256](source-hashes.sha256); this is not a
full dependency or toolchain manifest.

Before considering use outside this diagnostic, build a separate benchmark APK
and compare it with the synchronous long-sentence baseline on an isolated
emulator and real phones. Capture first output write, full playback, underruns,
model load and memory; force Stop and seek while alignment is active, then
verify that no old-session words or warnings appear and that playback can
restart. Test a busy prior worker, loader failures, callback/frame races, and
segment pruning. Obtain independent word-boundary labels and blind sentence
transition listening. Neither structural intervals nor a faster first write
would prove acoustic accuracy or audible seamlessness.

## One emulator experiment

A private API 35 x86-64 emulator ran the separate ARM64 diagnostic APK under
translation with audio disabled. The installed APK, the same 1,977-byte fixture,
and six Phonon/unsigned CTC files matched their host hashes. Real 1.5 GiB
preboot and 1 GiB postboot allocations succeeded; the private AVD, ADB server,
and display were removed after completion. [The runner](run-emulator.py),
[raw events](benchmark.json), model manifests and logcat are retained.

For this single uncontrolled run, synthesis generated 954,240 frames (39.76 s)
and the first output-write attempt occurred 94.56 s after synthesis began,
about 59 ms after complete sentence generation. The event named
`alignment_complete` has `outcome: deferred_pending` and zero intervals: it is
an early compatibility event, **not completion of background alignment**. The
controller stops at first write; it did not verify worker completion, warning
display, highlighting, playback drain, cancellation, or seek. The harness's
`alignment_after_synthesis_ms` field describes that early event and must not be
interpreted as CTC duration.

The [previous synchronous diagnostic](../android-phonon-windowed-path-2026-11-09/)
using the same text and model files attempted first write at 239.91 s, after
alignment. The two runs are not a controlled performance comparison: they were
single sequential runs with uncontrolled host load and different synthesized
PCM hashes. Both use debug instrumentation and translated emulation. Neither
establishes phone latency, audible output, word-timing accuracy, or seamless
playback.

The tested APK's `model_ready` event incorrectly reported `alignment_pending`
and `alignment_deferred` as false for this feature. Source was corrected after
the run; the correction has not been runtime-tested. [Build source hashes](build-sources.sha256)
identify the tested sources; the earlier source-hashes file was refreshed for
the corrected sources. This is not a complete dependency/toolchain snapshot.
