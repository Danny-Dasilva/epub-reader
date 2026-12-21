# NativeActivity JNI emulator control

This minimal app exercises `android-activity`'s real NativeActivity entry
path before `android_main`, without GPUI, model files, or reader application
code. It reports `JNI_CONTROL: ANDROID_MAIN_ENTERED` and checks exception
states in logcat. It is a diagnostic control, not a reader, latency benchmark, or proof
of behavior on physical ARM hardware.

## 2026-11-08 result

On the isolated Android 15 Google APIs x86_64 emulator described in
[`../results/android-emulator-startup.md`](../results/android-emulator-startup.md),
the x86_64 binary entered `android_main` and remained alive (PID 3397). The
ARM64 binary of the same source and dependency versions, executed through the
emulator native bridge, aborted before entering `android_main` at
`android-activity-0.6.1/src/init.rs:277` with `Failed to get Application
instance: JavaException` (PID 3593). The reader's ARM64 APK also reproduced
its earlier `JavaException` abort on this emulator during the same session.

The result demonstrates that GPUI and reader initialization are not necessary
to reproduce a similar failure in this emulator. It is consistent with an
ARM/native-bridge interaction or architecture-dependent behavior, but does
not isolate the root cause or establish which behavior occurs on a physical
ARM phone. Setting the emulator's `debug.checkjni` to `0` did not prevent the
reader crash; whether this disabled all runtime JNI checking was not verified.

In a subsequent emulator reboot, the same ARM64 control built with Rust's
unoptimized dev profile reached `android_main` and remained alive (PID 2949).
Its debug-signed APK SHA-256 was
`03561a51b15f9357784a52b09c46702b4a5950104b5d0154222f837ebf5244e2`.
This is consistent with optimization-sensitive or other build-profile-sensitive
behavior in this environment. A profile changes more than optimization and the
emulator reboot is an additional variable, so it does not prove a compiler bug
or identify a safe release-build workaround. A repeatable controlled profile
matrix and physical ARM testing are still required.

On that same later emulator boot, two further ARM64 release-profile trials
both aborted before entering `android_main`: opt-level 3 with `lto=false` and
`codegen-units=16` failed inside JNI with `Expected an exception after
ExceptionCheck`, and opt-level 1 with the same LTO/codegen settings failed
getting the Application instance with `JavaException`. Each was run once.
This does not rule out other variables, but disabling LTO alone or reducing
optimization to level 1 did not resolve the observed failure. Do not infer a
production workaround or physical-device outcome from these controls.

In a later same-boot A/B, the optimized ARM64 control with the Android app's
vendored `jni` ExceptionCheck unsigned-byte normalization entered
`android_main` and survived in five of five attempts; the unmodified upstream
control entered in zero of five and logged `JavaException`. A further patched
control verified a clean exception state, successfully thrown exception,
pending state, and cleared state. The patched startup control APK SHA-256 was
`290357e74398ee70f272c8cc231e18a2fec529696c1c96fb7f2dc431c74bca0f`;
the separate exception-semantics control APK SHA-256 was
`12e04579138f2d437c65d3f8a6243e84b4683ee2c086e8184f9473816ddb71b0`.
The original comparison APK was not retained with a captured hash. These
results motivate the narrow patch but do not prove root cause, verify other
JNI boolean calls, or establish physical-device compatibility.

Both control builds used Rust 1.97.1 release profile, NDK 27.1.12297006,
`android-activity` 0.6.1, `jni` 0.22.4 and the same dependency versions in this
lockfile as the corresponding packages in the reader's then-current Android
lockfile. The ARM and x86_64 APK SHA-256 values were respectively
`2dbdd3c44e2a8288c4ef541bd3df9ca3a0f3eb51aabacf2921f3941f1116f500` and
`48cba7f9b7b4a063e9ad4d87ba1a10c6775b95804e5f66c913434eddb5850194`.
The x86 APK was rebuilt from the unchanged x86 binary after its successful run
to capture its hash; it was not itself relaunched after that rebuild. APKs are
debug signed and not committed.

## Reproduction

Copy this directory to an isolated temporary workspace. Install Rust 1.97.1
with both `x86_64-linux-android` and `aarch64-linux-android` targets, Android
SDK 36 and NDK 27.1.12297006. Build the Rust crate twice using the matching
NDK linker (`x86_64-linux-android26-clang` or
`aarch64-linux-android26-clang`). For each trial package only that ABI's
`libjni_control.so` under `gradle/app/src/main/jniLibs/x86_64/` or
`gradle/app/src/main/jniLibs/arm64-v8a/`, respectively. Build with the main
project's Gradle wrapper, passing `-p` to the copied `gradle` directory.

Use an isolated emulator and explicit ADB serial. Uninstall the control app
between ABI variants before reinstalling, because package replacement can
retain the selected ABI. Launch `app.narrator.jnicontrol/android.app.NativeActivity`,
then inspect process survival and `RustStdoutStderr`/`libc` logcat messages.
An `am start -W` status alone does not mean the native app survived startup.
Record the emulator image, translation mode, APK/library hashes and runtime
configuration. Never substitute emulator results for physical-device testing.
To reproduce the patched variant, add a Cargo `[patch.crates-io]` override
pointing `jni` at `rust-mobile/apps/android/vendor/jni-0.22.4` before building;
remove it to build the upstream comparison. In the updated control, verify
`EXCEPTION_SEMANTICS clean=true thrown=true pending=true cleared=true` as well
as process survival. The earlier startup A/B used the older control source that
only logged entry into `android_main`.
