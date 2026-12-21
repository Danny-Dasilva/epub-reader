# Rounded chapter track

The normal Android APK SHA-256 `60cef40f57c878e8b2bd884648796796e96b58605ceb4bd87c67ae268ec307e7` ran on a disposable Android 15 x86-64 emulator at 320 × 640 with staged Leokani and eSpeak. The [playback capture](after-test.png) shows rounded outer ends and the current-position marker while the played and queued regions remain contiguous. The existing [live timeline test](../emulator-current-live-queue/LiveTimelineTest.java) observed nonzero prepared and queued counts, performed an accessible seek, and saw playback advance afterward; see [output](test-result.txt). The crash buffer was empty.

This is a single viewport and silent emulator run. It does not establish touch-drag behavior, other themes or screen densities, audible playback, timing accuracy, or Moto appearance.
