# Live preparation sentence label

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation and a 320 × 640 dp viewport ran the default APK (SHA-256
`eb9fb4efaae4ffa8617203725ee064acb18fedff442bbc55464ddce45eef51ed`). It
used the [two-sentence synthetic book](../emulator-sky-next-transition/book.json),
local Sky and eSpeak, and the unsigned Android CTC model with precise timing
enabled. The controller opened the book and immediately pressed Play.

An [initial layout](initial-wrapped.png) put the phase on an orphaned line.
After revising it, the timeline displayed [preparing sentence 1 · speech](frame-05.png)
and then [preparing sentence 2 · speech](frame-10.png), separately from the
queue counts. The reader later showed [playback finished](frame-19.png). The
sampled crash buffer was empty; the private emulator and ADB server were
stopped afterward.

This checks a short English fixture in one viewport. It does not establish
word-timing phase rendering, behavior with large sentence numbers, other
themes, accessible screen-reader output, audible continuity or physical-phone
performance. A sampled [waiting-for-audio state](frame-15.png) shows this run
did not establish uninterrupted playback.
