# Manual pause across background and return

An isolated Android 35 x86-64 emulator with ARM translation and silent output
ran default-feature APK SHA-256
`0dac9bed6ed21a684452ce88e78c674718c1f52c72734fe5a5e941bd30430b6d`,
with local Leokani/eSpeak assets and the synthetic long-sentence fixture from
[`android-follow-return-2026-11-09`](../android-follow-return-2026-11-09/README.md).
The background playback setting was left at its default, off.

The reader was [playing](playing.txt) before its pause button was pressed.
Android then reported [paused at 13,917 ms](paused.txt). After Home, the
[activity dump](home-activities.txt) showed the launcher resumed and the
reader task invisible; the media session stayed [paused](hidden.txt). After
return, it remained [paused at the same position](returned-settled.txt), and
the [screen](returned.png) showed Paused and a Play button. Pressing Play
explicitly returned the session to [playing](resume.txt). This is a controlled
repeat of the inconclusive manual-pause attempt in
[`emulator-background-setting`](../emulator-background-setting/README.md).

These are media-session and visual observations from one silent emulator run.
They do not test audible output, Bluetooth, notification commands, process
death, rapid transitions, other lifecycle races or physical-device behavior.
The emulator and private ADB server were shut down afterward.
