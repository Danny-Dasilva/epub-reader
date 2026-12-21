# Sky next-sentence contention before the change

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
silent output and a 320 × 640 viewport ran diagnostic APK SHA-256
`bdbedded07ac02609d6f48d43e4d70d8fc503e5dbff0e74ae1c5204c3bcf1384`.
The synthetic parsed [book](book.json) used local Sky, eSpeak and the unsigned
Android CTC model with precise timing enabled. The controller waited until
preload began synthesizing the second sentence, then pressed Play while the
first sentence was selected. The [trace](events.log) shows the second preload
ending `complete=false`, a 21,069 ms voice-lock wait, a cache hit for the first
sentence with three word timings, and a cache miss for the second. First audio
submission occurred 21.284 seconds after the Play marker. The sampled crash
buffer was empty.

This is one instrumented emulator run, not an audible latency or continuity
measurement and not a physical-phone benchmark. The private emulator and ADB
server were stopped afterward.
