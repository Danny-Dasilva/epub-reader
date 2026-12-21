# Current normal APK: live chapter timeline

The normal APK (`2b7b82de0dd4c14cc50c2ca6c1e8d25d69301938cee5e174135f88dd0e95cdb7`) ran with the local Leokani model and a 24-sentence synthetic book on a silent Android 15 x86-64 emulator with ARM translation at 320×640 dp. The [UI Automator result](test-result.txt) observed 24 prepared sentences and 15 fully generated sentences queued or entering the queue. It then sought to sentence 12 and observed playback advance to sentence 16 with eight queued. The [capture](after-test.png) shows the chapter timeline and expanded statistics; the crash buffer was empty.

This checks displayed state and seek behavior, not audible sound, physical touch, spoken TalkBack, acoustic word timing or Moto performance. Queue bookkeeping was separately sampled in a [diagnostic audit](../emulator-queue-accounting/README.md).

The [runner](run.py) uses a disposable AVD and private ADB server and requires local SDK/model assets and the test JAR described in [the earlier run](../emulator-latest-live-queue/README.md).
