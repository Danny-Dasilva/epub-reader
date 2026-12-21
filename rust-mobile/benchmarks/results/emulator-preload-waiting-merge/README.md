# Live timeline after waiting-range optimization

A disposable Android 15 x86-64 emulator with ARM translation used the normal APK and the existing synthetic 24-sentence Leokani fixture. The UI Automator [test](test-result.txt) observed 24 prepared and 15 queued at sentence 9, then sought and observed sentence 16 with eight queued. The sampled crash buffer was empty. The test does not independently audit buffer contents or exercise the large failure-and-trim scenario used by the host benchmark.

This was a silent emulator test, not a measurement of acoustic continuity, word timing, frame rate, or physical-device performance. Reproduction uses [run.py](run.py), the fixture and staged assets named in the script, and the UI Automator jar from the [earlier test](../emulator-latest-live-queue/README.md).
