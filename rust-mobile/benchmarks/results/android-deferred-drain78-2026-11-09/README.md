# Deferred alignment drain retry with operation-level ADB diagnostics

This is a follow-up to the two incomplete runs in the [drain-lifetime
experiment](../android-deferred-drain-lifetime-2026-11-09/README.md). The same
test-only diagnostic APK and synthetic one-heading EPUB were used. Its Rust
instrumentation pauses output at producer queue closure so that a live CTC
call might publish while the output drains; this is not the normal app.

On 2026-11-09, a private API 35 x86-64 emulator using ARM64 translation,
SwiftShader and disabled audio booted and passed real 1.5 GiB preboot and 1 GiB
postboot allocation checks. Its installed APK and all six staged
Phonon/unsigned CTC model files matched their host hashes; the local fixture
hash matched the original attempt. After model staging,
the runner obtained a `device` ADB state and three successful shell preflights.

The current benchmark controller's redacted operation label identifies the
previously opaque error as **`adb shell am broadcast failed (1): transport
closed`**. The result lacks a `native` trials field, which the controller only
creates after the initial capability check and fixture staging; its control
flow therefore locates this failure in the initial capability-broadcast phase.
No synthesis, queue-closure, or CTC publication marker appeared in the
filtered [logcat](attempt1/logcat-live.txt). The test did **not** exercise the
drain fix, and it does not establish why the ADB transport closed or whether
the reader handled the broadcast. It is neither a playback failure diagnosis
nor acoustic, performance, or physical-device evidence.

Raw [benchmark output](attempt1/benchmark.json), [emulator log](attempt1/emulator.log),
[host model hashes](attempt1/host-model.sha256), [guest model hashes](attempt1/guest-model.sha256),
and [runner](run-emulator.py) are retained. The private AVD, emulator, ADB
server, X display, and workspace scratch were removed on the runner's failure
path. The runner checks for occupied ports/display before starting and reserves
real bytes; its hard-coded paths and unique ports must be inspected and changed
before any repeat. No existing AVD, model, or normal APK was modified.

The diagnostic APK SHA-256 is
`e0e5bacf994e5b228b4b368f84be80e4d5b41907305d34f9bec03c3b01fbeb5a`;
the fixture SHA-256 is
`9c411f09306b4faf09abffe3fdbde3ae049f77200106670f7b292700cca7aa0d`.
The [runner](run-emulator.py) SHA-256 is
`8a022e4f8ba06bcd96514199949a60ff81ef3fbb1b8f948ff47e484ee642738a`,
and the benchmark controller SHA-256 was
`7dd6392be2fcccd001ab0f53af2d32ea6a8eff1382a1e87dd8c8e6d86416b7aa`.
The diagnostic APK's earlier build provenance and instrumentation patch are
in the original drain-lifetime report. The current controller was read from
the workspace, not a hermetically frozen source tree.
