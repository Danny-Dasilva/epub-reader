# Synthetic Android Binder reconnect probe

One fresh API 35 x86-64 emulator with SwiftShader and audio disabled installed
the standalone [Binder prototype](../../../prototypes/android-binder81/README.md).
The installed APK SHA-256 matched the local diagnostic APK. The runner passed
real 1.5 GiB preboot and 1 GiB postboot storage allocations, used a private
AVD, ADB server, and crash-report settings, and removed its private resources.
It did not target any physical device or pre-existing emulator.

The started synthetic service remained PID 2401 while the first renderer PID
2310 killed itself. A second renderer PID 2542 bound through Binder to that same
service and epoch, synchronized state, replayed the original START, sought to a
new synthetic session, verified stale STOP was rejected, and stopped the new
session. The Activity emits `SECOND_OK` only after all those checks pass. See
the [log](logcat.txt), [result](result.txt), [APK hash](hashes.txt), and
[selected source hashes](source-after.sha256). The latter were taken after
build and are not a hermetic source or dependency provenance record.

The [first attempt](../android-binder81-2026-11-09/emulator.log) failed before
boot because the emulator could not connect to its private X display. The
successful run used `-no-window`; this change avoids that display dependency.
Both attempts preserved existing devices and files.

This test used a short-lived **started service**, not an actual foreground
audio service, Rust job, Binder death callback, or production application. It
does not establish continuous speech, Android background restrictions,
robust reconnection under concurrency, real GPU cleanup, or phone behavior.
