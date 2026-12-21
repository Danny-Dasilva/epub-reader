# Current APK: live chapter queue and seek

The debug APK with SHA-256 `c653f72dacbdf12e078614f0de6658c4312dfc0556ec88feb6e492efd8697939` ran in a disposable Android 15 x86-64 emulator with ARM translation, a 320×640 dp display and audio disabled. It used the local Leokani model and the [24-sentence synthetic book](../emulator-submitted-prefix/book.json).

The [UI Automator test](../emulator-current-live-queue/LiveTimelineTest.java) observed 24/24 sentences prepared and 15 fully generated sentences queued or entering the queue, then used the accessible chapter slider to seek. The subsequent observation was sentence 16/24 with eight queued. See the [test output](test-result.txt) and [capture](after-test.png). The crash buffer was empty.

This checks displayed state and accessibility seek behavior; it does not independently audit the queue, test touch dragging or spoken TalkBack, evaluate audible transitions or word timing, or establish performance on the Moto. It does not exercise the completed-position marker fix. The Moto was absent from ADB.

Reproduce with `python3 rust-mobile/benchmarks/results/emulator-timeline-current-apk/run.py`, the staged SDK and model assets, and `/tmp/narrator-queue-current/test.jar` built from the linked Java test as described in the [earlier run](../emulator-latest-live-queue/README.md). The script uses a private ADB server and removes its disposable AVD after the run.
