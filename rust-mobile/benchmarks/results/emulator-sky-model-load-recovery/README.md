# Stopped preparation: timing-model load recovery

On 2026-11-12 an isolated Android 15 x86-64 emulator with ARM translation,
320 × 640 viewport and silent output ran default-feature APK SHA-256
`1c3a806c4189055b46f0d4eddbea6bcc8b54fa3c86b01e3a299034c3467e51ee`.
It used Sky, local eSpeak data and the synthetic parsed [book](book.json).

The test deliberately staged the signed host CTC model, which this Android
runtime could not load. Stopped preparation displayed a
[load-failure message and Download word timing action](warning.png). The
[log](preload-errors.txt) records the model-load errors. Tapping the action
started the normal [download](install-start.png); the app reported the model
ready and resumed preparation. Both sentences subsequently became prepared
and retained, with the second track segment in the aligned color
([capture](repaired.png)). The installed graph and vocabulary matched the
Android installer hashes in [model-sha256.txt](model-sha256.txt).

After a restart with the repaired model, the separate synthetic
[`NASA speaks.` fixture](unsupported-book.json) failed transcript preparation
and showed one sentence not prepared, without the model-download warning
([capture](unsupported.png)). The crash buffer was empty when sampled.

This is one silent emulator run. It does not establish that every load failure
is fixed by downloading again, or test download cancellation, phonon,
playback, acoustic timing, low-memory failures, other lifecycle races or a
physical phone. The emulator and private ADB server were shut down afterward.
