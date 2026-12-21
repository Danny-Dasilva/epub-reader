# Sky clock-time highlight on Android

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation and a 320 × 640 dp viewport ran the default APK (SHA-256
`7545ec70e91654625e176d37acd17cbcd6cc78e771ef9b326a30ec331e144df6`).
The [synthetic book](book.json) contained `At 3:30 we left.` The emulator
used local Sky and eSpeak, the unsigned Android CTC model and precise timing.

The [recording](playback.mp4) and extracted [frame](clock-highlight.png)
show the full `3:30` source range highlighted. The [final screen](after.png)
shows playback completion. The sampled crash buffer was empty. The private
emulator and ADB server were stopped afterward.

This is one silent visual check. It does not measure timing against audible
speech, establish natural pronunciation or generalize to other clock forms,
fonts, books or physical devices. See the [host probe](../sky-clock-transcript-2026-11-12/README.md)
for the candidate pronunciation checks and chunking comparison.
