# Current Android reader smoke test

A disposable Android 15 x86-64 emulator with ARM translation, software graphics and silent output ran the default debug APK, SHA-256 `08b43638f602a54de628516d38a2f7c70fe2acdec7c85c03776aecc003512b9a`. It used a synthetic 24-sentence book and locally staged Leokani and eSpeak assets. No Moto was connected.

- [Reader without a voice](reader.png) and [expanded chapter details](details.png) showed the initial position and model-install prompt.
- A midpoint track tap selected [sentence 13 and 50%](seek.png). The library subsequently displayed that saved position after restarting the app.
- With the voice staged, stopped preparation showed [8 prepared, 8 retained and 3 still to prepare](preparation.png).
- During silent playback, [sentence 19](playback.png) had a word mark and the track showed four queued sentences. Playback subsequently showed [100% and finished](completed.png).

These are single screenshots from one synthetic book, not a timed trace. The test did not independently verify the queue counts, word alignment, touch accuracy under load, accessibility, audio continuity, sound quality, lifecycle or real-device performance. Leokani word timings are model-derived. The emulator and its disposable 1.3 GB working directory were removed afterward.
