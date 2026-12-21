# Android clock time with zero minutes

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation and a 320 × 640 dp viewport ran the default APK (SHA-256
`afac5d10d0e011df33e606128ad10558e397884cee4ed283017bb6c65169292a`).
The [synthetic book](book.json) contained `At 3:05 now.` The emulator used
local Sky and eSpeak, the unsigned Android CTC model and precise timing.

The [recording](playback.mp4) and extracted [frame](clock-highlight.png)
show the complete `3:05` source range highlighted. The [final screen](after.png)
shows playback completion. The sampled crash buffer was empty, and the
private emulator and ADB server were stopped afterward.

This checks one visual range with silent output. It does not establish audible
pronunciation, timing against speech, the `12:00` Android path or behavior on
physical devices. See the [host probe](../sky-clock-zero-transcript/README.md)
for pronunciation matching and model intervals.
