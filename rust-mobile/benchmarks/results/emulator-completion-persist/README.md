# Completion persistence smoke test

On 2026-11-11 an audio-disabled Android 15 x86-64 emulator with ARM
translation and 720×1604 / 280 dpi override ran experimental Sky APK
`ef61cebf225646cfde1b04cd4961ddecf3a6fa4fb98dce41d534eb45c2803a56`.
A synthetic five-sentence EPUB and the Leokani voice were staged. Playback
reached [100%](finished.png), and the app-private synthetic progress record
contained `sentenceFinished: true` and a 100% preview. Returning to the
[library](library.png), restarting the app, and [reopening](reopened.png)
preserved 100% in both screens. Moving back one sentence showed
[60%](moved-back.png); the saved record then had `sentenceFinished: false`.

This is one natural-finish run on a disposable emulator, with audio disabled.
It does not establish audible completion, cancellation and failure behavior
on Android, multi-chapter or sleep-timer behavior, crash durability during a
write, physical-device behavior, accessibility, or full parity. The emulator,
private ADB server and temporary voice copies were removed afterward.
