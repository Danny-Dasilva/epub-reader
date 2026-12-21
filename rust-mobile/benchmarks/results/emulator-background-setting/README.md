# Background playback setting smoke test

A private Android 35 x86-64 emulator with ARM translation and silent output
ran the default-feature APK SHA-256
`0dac9bed6ed21a684452ce88e78c674718c1f52c72734fe5a5e941bd30430b6d`.
The library contained a synthetic long-sentence fixture from
[`android-follow-return-2026-11-09`](../android-follow-return-2026-11-09/README.md)
and local Leokani/eSpeak assets. Samples below are Android media-session
reports, not acoustic measurements.

* With the default background setting off, the reader was playing
  ([sample](off-playing.txt)); after Home its settled state was paused at
  position 21,374 ms ([sample](off-hidden-settled.txt)). The immediate Home
  sample still said playing ([sample](off-hidden.txt)). Returning to the
  reader resumed playback at 21,510 ms ([sample](off-return.txt)).
* The settings switch visibly changed to [On](enabled.png). After Home, two
  samples remained playing and advanced from 57,505 ms to 66,549 ms
  ([first](on-hidden-1.txt), [second](on-hidden-2.txt)).
* An attempted manual-pause case was inconclusive: input arrived while the
  emulator was switching apps and opened a launcher activity instead of the
  reader controls. The recorded [pre-pause sample](manual-pause-before.txt)
  still showed playing; it is not a pause validation.

This is one silent emulator run. It does not establish audible continuity,
background service behavior under process or memory pressure, lock-screen and
notification controls, Bluetooth, all lifecycle races, or physical-device
behavior. The emulator and its private ADB server were shut down afterward.
