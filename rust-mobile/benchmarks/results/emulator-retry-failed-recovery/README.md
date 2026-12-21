# Retry after a simulated transient failure

A disposable diagnostic APK (`7e01063b5d82a58c7b74784cd5821a4ba7f90e5f7e20018cd97a5c9d3f1a7e69`) enabled `diagnostic-preload-retry-once`, intentionally marking the second synthetic sentence unavailable on its first attempt. The feature and its trace are disabled in the normal app.

In a silent Android 15 x86-64 emulator, the accessibility Retry action caused the real Leokani preloader to reattempt that sentence. The [trace](retry-trace.txt) records `Unavailable` on attempt 2 and `Retained` on attempt 4; the [UI test](test-result.txt) saw the failure control disappear afterward. The other two sentences remained retained without additional attempts in the trace. The crash buffer was empty.

The initial failure was injected, so this does not establish recovery from real model or storage failures, cache reuse during playback, speech quality, timing accuracy, physical touch, spoken TalkBack or Moto behavior. The [script](run.py) creates a private ADB server and disposable AVD and requires the local SDK, models, diagnostic APK at `/tmp/narrator-retry-audit/recovery.apk`, and a JAR built from [RetryRecoveryTest.java](RetryRecoveryTest.java) plus the existing legacy runner shim. The normal APK was restored (`9615e8ddc9d55f1a66721a72db594170a3497148cb68baf4b27997aba2022df8`).
