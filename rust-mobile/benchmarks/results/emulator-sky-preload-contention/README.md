# Sky preload contention before the handoff change

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
silent output and a 320 × 640 viewport ran release-profile diagnostic APK
SHA-256 `147fb3dd77e8457cb902cd0171bceb73fe1ea2c434de3959591c3507039e4aaa`.
The synthetic parsed [book](book.json) used local Sky and eSpeak assets with
precise timing off. The controller requested Play 40 ms after first-sentence
preload synthesis began. The [trace](events.log) shows synthesis returning
`complete=false`, playback waiting 66,638 ms for the shared voice lock, and
the selected sentence missing the cache. The emulator connection ended before
the first output marker or a final crash-buffer capture; total startup time
and the reason for the disconnection are unknown.

This is one synthetic, instrumented emulator observation, not a physical-phone
benchmark or an audible latency measurement. The private emulator and ADB
server were stopped during cleanup.
