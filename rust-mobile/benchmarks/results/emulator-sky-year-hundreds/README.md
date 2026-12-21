# Android four-digit year highlight

A disposable silent Android 15 x86-64 emulator with ARM translation at 320 × 640 dp ran the default debug APK (SHA-256 `71e4aaf0622d8c8bf042c62c09a2332c5cf30ed542c11e8ebd96f28227a782cd`) with local Sky, eSpeak, and the unsigned CTC model. The synthetic [book](book.json) contains `In 1990 it began.` The [recording](playback.mp4) and extracted [frame](year-highlight.png) show the complete `1990` source range highlighted; [the final screen](after.png) shows playback completion. The crash buffer was empty.

This verifies the rendered range for one sentence with silent output. It does not establish timing against speech, audible pronunciation, other years, or physical-device behavior. The [host probe](../sky-year-hundreds/README.md) documents the pronunciation and model intervals.
