# Phonon pipeline cancellation and benchmark attribution

Two interruption scenarios used the gated `benchmark-pipeline-first-write`,
`benchmark-sentence-trace`, and `benchmark-output-trace` build on Android 15
emulator-5580 with ARM translation and audio disabled. The source-mappable
fixture contains 39 repeated `9876` numbers, not representative prose. The
controller pressed the visible Library button to interrupt playback; no user
data was cleared. Device/host load and temperature were not controlled.

* After the long request emitted its first generated PCM chunk, returning to
  Library and starting the short fixture produced a new `model_ready`, the
  expected text `The bright lighthouse shines.`, an alignment event, and an
  output write. This is evidence that the replacement job passed the playback
  lock; it does not measure cancellation latency or audible playback.
* A second long request generated 954,240 frames at 24 kHz (39.76 seconds).
  The alignment report recorded 156 normalized spoken words, `alignment_error`
  and zero display words. This classification does not identify the precise
  alignment failure. After output submission began, returning to Library yielded
  a `trace_output_end` with `session_alive=false` and a subsequent short
  session produced its own expected text and output. `output_failed` and
  `producer_error` were true in these canceled-output snapshots; they represent
  the interrupted write path and are not an uncanceled success result.

The [first run](cancel-result.json) and [raw events](cancel-events.jsonl) also
exposed a debug-instrumentation race. The canceled long worker emitted a
1,920-sample `synthesis_complete` into the newly activated short run *before*
the short run's own `model_ready` and `synthesis_start`. The short run's
independent sentence-scoped trace later recorded 51,840 samples. Its global
completion metric is therefore invalid, although its expected text, later
alignment and output were observed. This is a benchmark attribution finding,
not evidence of production audio contamination.

Playback now captures the benchmark run ID at UI session start and passes it
through the service job. Its worker events and sentence/output traces are
accepted only for that originating run, so a delayed old worker cannot claim a
new run's once-only event slot or advance its sentence trace. On a [recheck](fence-result.json),
canceling after initial long PCM and starting the short fixture produced a
51,840-sample global completion after its own start, matching its independent
sentence trace; [events](fence-events.jsonl) retain the order. The recheck did
not repeat the full long-output interruption. Two standalone fence tests pass;
normal, benchmark-only, cold-overlap and primed-observe Android cargo checks
passed. This test assumes the benchmark controller's unique run IDs.

The initial controller mistakenly sent an absolute path and a nonconforming
fixture name, which the debug receiver rejected; no playback occurred in that
attempt. It was interrupted and removed its own temporary files. The corrected
controllers are retained for inspection, but include this machine's absolute
paths, a fixed emulator serial and touch coordinates, and are not portable test
commands. The diagnostic APK hashes were `57f30e5233180d9f351d729e56e79e2f98d19c365be6d14fef77948fa6d93b5d`
before the fence and `2758117b715b8daec748c2761182b0aa4fe07bb69e61051c79c31c9946fa12e3`
after it. The shared workspace was not frozen, so those hashes identify APKs,
not a reproducible whole-source snapshot. After each experiment the original
APK was reinstalled, staged APK/JNI matched backups, and the library JSON
SHA-256 matched its pre-test value. No claim follows about physical Android,
audible continuity, human word alignment, or reliable rapid cancellation.
