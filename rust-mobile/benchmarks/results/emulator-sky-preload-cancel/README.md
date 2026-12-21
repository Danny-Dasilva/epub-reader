# Cancelling a pending Sky preload handoff

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation
ran diagnostic APK SHA-256
`bdbedded07ac02609d6f48d43e4d70d8fc503e5dbff0e74ae1c5204c3bcf1384`
with the synthetic [book](book.json), local Sky assets, silent output and
precise timing off. The controller pressed Play during first-sentence preload,
captured the [pending Cancel control](pending.png), then tapped Cancel and
captured [Playback cancelled](cancelled.png). The [trace](events.log) contains
no playback-lock or first-output marker in the following six seconds. The
sampled crash buffer was empty.

This checks one cancellation during synthesis, not later cache completion,
all navigation or lifecycle races, acoustic output or a physical device. The
private emulator and ADB server were stopped afterward.
