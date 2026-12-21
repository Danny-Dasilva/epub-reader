# Generation-speed preference persistence

On 2026-11-12 a fresh, disposable Android 15 x86-64 emulator with ARM
translation and a 320 × 640 viewport ran debug-signed APK SHA-256
`00e3e93d2c9ced2fe45335a2bc0e716035e8d89bd3236a599211b231833ff86b`.
The 1.05× generation default was visible initially. Selecting 1× changed the
[selected control](selected-100.png) and wrote
`generation_speed_percent=100` to the app's private preferences. After a force
stop, reopening the synthetic book and settings showed [1× selected](reopened-settings.png)
and the [same stored value](settings-after-restart.xml). Playback speed stayed
at 1×. The crash buffer was empty when sampled.

This tests one change and one process restart without a voice model; it does not
test audio, selecting 1.05× after another choice, app upgrades, Android
activity recreation, or a physical device. The emulator and its private ADB
server were stopped afterward.
