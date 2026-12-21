# Cached sentence sample rate

Cached PCM now carries its validated sample rate. Admission rejects unsupported
rates and playback/preload reuse requires the cached rate to match the output
rate. Leokani preload also explicitly validates its reported rate; the current
Leokani implementation reports 24 kHz. This metadata is a prerequisite for
considering cached audio before loading the voice engine, not an early-start
implementation.

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation ran diagnostic APK SHA-256
`8fad906ea26342a7aab97e6b48368a9f0bf385a25bfb119fb22f08a49d7e9791`.
It used the [two-sentence synthetic book](../emulator-sky-next-transition/book.json),
local Sky/eSpeak and the unsigned Android CTC model. Play was requested while
the second sentence was being synthesized. The [trace](events.log) shows both
aligned sentences hitting cache with three word timings each and first audio
submission. The sampled crash buffer was empty. The private emulator and ADB
server were stopped afterward.

Two focused host sample-rate tests passed. The normal Android release and APK
passed staged-asset, ZIP and v2 signature checks. The dozing Moto was updated
without clearing data, and its installed APK hash matched
`b49c6b6c9287ffffd804fea6c876c8f0e17a0a1364216699fa4c0d4502582b67`;
the app was not launched there. The run does not exercise a mismatched-rate
model on Android, audible playback, timing accuracy or physical-phone behavior.
The voice-model lock still prevents this cache hit from starting audio early.
