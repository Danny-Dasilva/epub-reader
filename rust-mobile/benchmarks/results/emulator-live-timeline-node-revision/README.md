# Live timeline after accessibility identity changes

The normal debug APK (`c0cbff93156bc66447daa0a6ffa9c8309af876a512c548665fc563032db6811c`) ran in a disposable silent Android 15 x86-64 emulator with ARM translation, a 320×640 dp screen, local Leokani assets and a synthetic 24-sentence book. The [existing UI Automator test](../emulator-current-live-queue/LiveTimelineTest.java) observed 24/24 prepared and 15 queued, used the accessible slider to seek, then observed sentence 16/24 and eight queued. The [output](test-result.txt) includes the test's own pass message; the crash buffer was empty.

The [script](run.py) creates a private ADB server and disposable AVD. It requires the SDK, staged model assets, and `/tmp/narrator-queue-current/test.jar` built as described in the [earlier run](../emulator-latest-live-queue/README.md). The harness requires an explicit test success message and rejects runner aborts.

This samples displayed queue state and accessibility seeking, not independent queue accounting, audible playback, acoustic word accuracy, natural transitions, spoken TalkBack, or Moto performance. The phone was not connected.
