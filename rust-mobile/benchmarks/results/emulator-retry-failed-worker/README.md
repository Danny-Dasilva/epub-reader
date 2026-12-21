# Failed sentence retry reaches the worker

A disposable diagnostic APK (`d232802dcd4d3df6fa9242517b6d1da006cc4b2b6af67ae6106baf301e6a5229`) enabled `diagnostic-preload-retry`, which logs sentence indices and outcomes without book text. In a silent Android 15 x86-64 emulator, the oversized sentence first produced `Unavailable` at attempt 2. After the accessibility Retry action, the [trace](retry-trace.txt) shows the same sentence attempted again at attempt 4 and still `Unavailable`. The other two sentences had been retained and were not resynthesized in that trace. The [UI test](test-result.txt) passed and the crash buffer was empty.

This verifies the retry reaches the worker for one persistent failure; it does not establish recovery from that permanent limit, audible playback, timing, physical touch, spoken TalkBack or Moto behavior. The [separate one-time failure experiment](../emulator-retry-failed-recovery/README.md) checks a successful recovery. The normal APK was restored (`9615e8ddc9d55f1a66721a72db594170a3497148cb68baf4b27997aba2022df8`).

The [script](run.py) uses a private ADB server and disposable AVD, expects `/tmp/narrator-retry-audit/diagnostic.apk` built with the diagnostic feature, and uses the test JAR and fixture described in the [normal-build check](../emulator-retry-failed-preparation/README.md).
