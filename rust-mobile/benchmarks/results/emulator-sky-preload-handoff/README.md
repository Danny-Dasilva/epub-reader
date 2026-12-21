# Sky preload handoff after the change

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
silent output and a 320 × 640 viewport ran release-profile diagnostic APK
SHA-256 `bdbedded07ac02609d6f48d43e4d70d8fc503e5dbff0e74ae1c5204c3bcf1384`.
The synthetic parsed [book](book.json), local Sky and eSpeak assets, and
precise-timing-off setting matched the
[earlier contention case](../emulator-sky-preload-contention/README.md).
The controller requested Play 41 ms after first-sentence synthesis began. The
[trace](events.log) shows synthesis finishing with `complete=true`, the
selected sentence hitting cache with zero word timings, and first audio
submission 47.419 seconds after the Play marker. The lock marker reported
zero milliseconds after the handoff. This is submission, not audible output.

The sampled [crash buffer](crash-log.txt) contains a crash in the emulator's
Google wallpaper process; it does not show an app crash. This is one unpaired
emulator run and does not establish a phone latency improvement, acoustic
quality, precise-timing behavior, memory-pressure handling or all cancellation
races. The private emulator and ADB server were stopped afterward.
