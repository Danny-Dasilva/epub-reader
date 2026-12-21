# Sky title highlighting on Android

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation and a 320 × 640 viewport ran default-feature debug-signed APK
SHA-256 `67d309904202b359d0ddbd8092037a8bd83d32e27b1bb610f945017b548db79d`.
The synthetic parsed [book](book.json) used the 1.05× generation default,
local Sky and eSpeak files, and the unsigned Android timing model (SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`).

Stopped preparation showed [two retained sentences](preload-3.png) with an
aligned track segment. During playback, the [recording](playback.mp4) showed
the separate [Mrs.](mrs-highlight.png) and [Ms.](ms-highlight.png) word
highlights, and the later [screen capture](playback-7.png) showed 100% and
playback finished. The crash buffer was empty when sampled. The private emulator
and ADB server were stopped afterward.

This establishes visible behavior for two synthetic title examples. The
recording is silent, and these observations do not establish audible quality,
human-measured word-boundary accuracy, other titles, full-chapter performance,
accessibility or physical-device behavior.
