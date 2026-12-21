# Sky playback at the web generation-speed default

On 2026-11-12, a disposable Android 15 x86-64 emulator with ARM translation,
silent output and a 320 × 640 viewport ran the default-feature debug-signed
APK SHA-256 `00e3e93d2c9ced2fe45335a2bc0e716035e8d89bd3236a599211b231833ff86b`.
The fresh app used the new 1.05× generation default. Auto selected a locally
staged Sky model with eSpeak and the unsigned Android CTC timing model
(SHA-256 `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`).
The synthetic parsed book contained “NASA called. FBI arrived.”

Stopped preparation progressed from [zero](preload-0.png) to [one](preload-1.png)
and then [two retained sentences](preload-3.png), with one explicitly reported
as lacking word timing. Playback showed the expected [sentence-level warning](playback-0.png)
for the unsupported acronym and [reached 100%](playback-1.png). The crash buffer
was empty when sampled. A later automated preference tap hit playback speed
instead of generation speed; it is not evidence of generation-speed persistence.

This is a silent functional smoke test. It does not establish audible quality,
word-boundary accuracy, transitions, timing at other rates, cache-hit identity,
physical-device behavior or full reader parity. The emulator and private ADB
server were stopped afterward.
