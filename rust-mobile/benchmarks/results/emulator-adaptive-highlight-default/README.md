# Adaptive word-clock sampling in the Android reader

The normal Android build now schedules its next real audio-clock sample 8–33 ms
away according to the nearest known word start or end and playback speed. It
retains 33 ms when paused or when no suitable clock or word timing is known.
It does not extrapolate a playback position or create word boundaries.

Four scheduling unit tests passed. The normal Android release build and a
no-default-features release check passed. The normal APK SHA-256
`558e6d7b6a14a0559c6fb6f513b137f97c177981d720c09a09ee1a4945105150`
passed packaged-asset verification. In one disposable Android 15 x86-64
emulator with ARM translation, local Leokani and eSpeak assets, and a synthetic
five-sentence book, the [capture at 10 seconds](playback-10.png) showed a word
highlight and the [20-second capture](playback-20.png) showed completion. The
crash buffer was empty. A 24 kHz digital audio capture and separate screen
recording were retained; their clocks are not synchronized.

The earlier [fixed-versus-adaptive comparison](../emulator-highlight-poll-comparison/README.md)
reported lower sample delay in three translated-emulator runs, with roughly
28–29 fixed versus 30–31 adaptive polls per second. One adaptive run reported
two underruns; causality is unknown. Those tests used model-provided timing,
not independently annotated speech boundaries. The current smoke test does not
measure latency, audible continuity, rendering smoothness, battery, CPU,
underruns or physical-device behavior. The Moto was not connected.
