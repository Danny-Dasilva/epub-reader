# Retrying a failed playback checkpoint

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation ran diagnostic APK SHA-256
`06c8d9a5abf7962f0f6e50034e992438e7ace1fbb774443a1a45c0078e973e18`.
It used the synthetic [one-sentence book](../emulator-sky-clock/book.json),
local Sky and eSpeak, and the unsigned CTC model with precise timing.

The controller made only the synthetic app's library directory read-only,
requested Play, and paused after the first audio-submission marker. The
[events](checkpoint-events.log) show failed checkpoint writes approximately
two seconds apart. The index had no progress [before](before.json) or
[during](during.json) the read-only interval. After the controller restored
directory write access, without another playback action, the [index](after.json)
contained the current unfinished sentence and the [screen](after-retry.png)
still showed paused playback. The sampled crash buffer was empty. The private
emulator and ADB server were stopped after the test.

The normal release and debug-signed APK passed staged-asset, ZIP and v2
signature checks. Its SHA-256 is
`6bc27b4afe8f27cdccdb60e183fccba9dbfac9e03acbd7e979352ace6851c642`;
it was installed on the idle, dozing Moto without clearing app data, and the
installed APK hash matched. It was not launched there.

This is one artificial permission failure and recovery. It does not establish
durability across process death during a write, all cancellation and seek
races, behavior under real disk exhaustion, audible playback, or physical-phone
playback. The diagnostic APK adds logging and was not installed on the Moto.
