# Android emulator startup investigation

2026-11-08. This is an emulator startup investigation, not a phone performance,
latency, audio quality, or highlight-accuracy measurement.

- Host image: installed Android SDK `system-images/android-35/google_apis/x86_64`,
  build fingerprint `google/sdk_gphone64_x86_64/emu64xa:15/AE3A.240806.043/12960925:userdebug/dev-keys`.
- Emulator 37.2.13.0, isolated AVD under `/tmp`, KVM accelerated x86_64 guest,
  SwiftShader graphics, no audio, ARM64 translation via `libndk_translation.so`
  (reported version 0.2.3); supported ABIs `x86_64,arm64-v8a`.
- APK: `app-benchmark-g2p-fallback.apk`, SHA-256
  `a0e0b84d827d950b11875af7f9b13d1ff808b35e75436df3850d388e737d2190`.
  It is an optimized, debug-instrumented ARM64 build, not a release artifact.
- `adb install` succeeded. `am start -W` returned `Status: ok`, but this only
  indicates the intent was accepted: the process aborted before showing UI and
  the launcher returned to the foreground. Two launches reproduced the failure.
- Logcat showed `libnarrator_android.so` loaded via the ARM64 native bridge,
  followed by `android-activity 0.6.1` panic at `native_activity/glue.rs:1001`:
  `Failed to attach thread to JVM: JavaException`, then `SIGABRT` in
  `android_main`. The wrapper's message covers its entire callback and is
  misleading about the exact failure.
- A temporary vendored dependency with debug prints demonstrated the JVM
  attach callback is entered, then its checked cast of the NativeActivity global
  reference fails with `JavaException`. In a further diagnostic build, attached
  `exception_check()` was false immediately before calling
  `env.find_class("java/lang/Object")`; that call returned `JavaException` and
  the exception check again returned false. Bypassing the first checked cast
  only advanced to a failing `getApplication` JNI call. The unsafe bypass was
  diagnostic only and is not applied to source.

This localizes the observed emulator crash to JNI wrapper or native-bridge
behavior before application UI initialization. It does not establish the
underlying cause or prove whether physical ARM64 devices are affected. The
raw JNI comparison below narrows the failure but leaves its cause unresolved;
independently testing a physical device remains necessary.

A separately authorized Pixel 10 Pro XL on Android 17 initially answered a
read-only property query, but its wireless ADB connection stopped responding
while the 111 MB benchmark APK transfer was underway. The transfer was
interrupted after repeated command timeouts; installation completion is
unknown. No physical-device measurements or web comparison were obtained.

Further diagnostics compared the APIs on the same attached thread: a direct JNI
`FindClass("java/lang/Object")` returned a non-null class with raw
`ExceptionCheck=false`; the unmodified `jni` 0.22.4 wrapper then returned
`Err(JavaException)` with no pending exception. A temporary build that added
pre/post logging inside the wrapper macro changed the outcome: its precheck and
postcheck were both false and the wrapped `find_class` succeeded, but the next
`getApplication` JNI call still returned `JavaException`. The instrumentation
changes behavior, so this does not identify a safe fix. The direct-JNI and
tracing patches were confined to `/tmp` and are not production changes.
