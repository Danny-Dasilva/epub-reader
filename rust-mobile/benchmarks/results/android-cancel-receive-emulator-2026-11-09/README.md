# Cancellation while the Android output queue is empty

A benchmark-only diagnostic exercised the current cancellation-aware queue
receiver on one newly created Android 15/API 35 x86-64 emulator with ARM64
translation, software graphics, and disabled audio. It used a separately
built debug APK (SHA-256
`1c2232fd79e4688891f4c801fff2c5e85d5a35b6519049a3797a4a0f1a2ae200`)
and a [synthetic marker EPUB](fixture.epub). The APK passed the bundled-asset
verifier. The diagnostic existed only in an isolated source overlay and is not
in the normal app: its feature requires an assertion-enabled benchmark build,
an active benchmark run and the exact synthetic title. [Patch](diagnostic.patch)
and [runner](runner.py) are retained for review.

After loading the locally staged Leokani frontend, the diagnostic queued 12,000
silent samples and held its producer for 12 seconds to simulate a model call
that could not be interrupted. The runner waited for all of these events:

1. The producer entered its timed wait.
2. The real Android output writer accepted the silent chunk.
3. The queue receiver timed out while the queue was empty and the producer was
   still held.
4. The runner tapped the ordinary Books control to cancel playback.
5. The existing output cleanup returned with `started=true`, `alive=false`,
   `output_failed=false`, and no reported stop error, before the producer was
   released.

The [raw result](result.json) records Android monotonic timestamps. The cleanup
marker followed the queue-timeout marker by 102.4 ms and preceded producer
release by 11.79 s. That is the difference between instrumented markers, not
an independently measured cancellation-to-silence, model-stop, or acoustic
latency. The artificial sleep models a blocked producer only; an actual ONNX
call and the scoped producer join remain non-preemptible. Output had been
started and a chunk accepted, but emulator audio was disabled. One sample does
not establish physical-device behavior, timing bounds, or battery impact.

An [initial attempt](first-inconclusive.json) canceled while the output writer
was still active (`output_failed=true`); it observed cleanup before producer
release but **did not test an empty queue**. The tightened retry added the
successful-write and actual queue-timeout markers described above.

Before and after the successful run, all 390 staged test-model/data file hashes
matched the local synthetic test seed ([source](models.sha256),
[before](models-before.sha256), [after](models-after.sha256)). The test APK was
installed only on the uniquely created `narrator_cancel42` AVD at explicit
serial `emulator-5622`. The earlier AVDs, their backups and any physical
Android devices were not touched. The disposable emulator and display were
stopped and only this test's AVD data directory was removed. The workspace
staged normal APK remains SHA-256
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`.

The isolated overlay's selected source manifest was captured **during** the
initial build and matched afterward; it is not an independent pre-build source
freeze. The diagnostic was rebuilt after adding the stronger timeout marker,
from that private overlay. Reproduction requires provisioning Android SDK/NDK,
GPUI and model assets, building the patch with
`--profile benchmark --features benchmark-cancel-probe`, packaging a separate
debug APK and preparing a fresh emulator. The runner contains this workspace's
absolute root and fixed 320×640 Books-button coordinate; review and adapt both
before reuse. It verifies the installed APK hash and removes only its uniquely
named fixture. No production APK or model should be replaced by the probe.
