# Isolated host: surface creation and Activity state

In the isolated process-lived host, attaching a newly created surface previously
called `set_active(true)` unconditionally. If the current Activity's Pause
command had already been processed, a later surface callback could therefore
mark the window active again even though no Resume had been processed. This
failure mode follows from the dispatch code; it has not been reproduced on an
Android device or emulator.

The prototype now tracks the last accepted Resume/Pause state per Activity.
A newly attached tagged surface uses that state; a new Activity does not inherit
an older Activity's resumed state. The legacy untagged path retains its previous
behavior. Six standalone lifecycle tests passed, including paused surface
creation and replacement Activity cases. These tests exercise the state helper,
not a real Android `Surface` or GPUI render callback.

An additional deterministic two-thread [schedule](../../../prototypes/android-host-lifecycle-race/dispatch_race.rs)
demonstrates an unresolved check-then-act gap: the render thread can validate
an old Activity token, a new Activity can register, and then the old callback
can execute. The test intentionally demonstrates that interleaving; it is a
model using the real generation predicate, not a trace of Android execution.
Repeating an atomic check alone cannot exclude registration immediately after
the check. Holding a registration lock across GPUI callbacks or surface/GPU
work could block Java's lifecycle thread or deadlock; a synchronous render
barrier has similar liveness concerns. An ordered asynchronous registration
command may restore eventual state but does not, by itself, eliminate a stale
callback already in flight. A safe ordering protocol remains to be designed and
tested.

The combined prototype, including concurrent IME work, passed an offline
`cargo +1.97.1 check --locked --release --target aarch64-linux-android` with
NDK 27.1.12297006. All 617 selected [source hashes](sources-before.sha256)
matched after the check. This is not a complete dependency snapshot and was a
compile check, not a packaged APK or Android runtime test. The production host,
staged APK and JNI library were not changed. GPU/WSI retirement, timeout policy,
IME handoff and physical-device behavior remain unverified.

From the repository root, run the deterministic tests with:

```sh
rustc +1.97.1 --edition=2021 --test \
  rust-mobile/prototypes/android-host-lifecycle-race/dispatch_race.rs \
  -o /tmp/narrator-host62-dispatch-race
/tmp/narrator-host62-dispatch-race
```
