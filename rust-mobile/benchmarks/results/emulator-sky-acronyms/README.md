# Sky acronym rendering and fallback

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
320 × 640 viewport and silent output ran default-feature APK SHA-256
`2e0fef436df560c4cb724511bd448ecd13736159bd72a6fff530b65a979296ef`.
Auto selected Sky using local eSpeak and the unsigned Android timing model;
the model hashes are in [model-sha256.txt](model-sha256.txt). The synthetic
[book](book.json) was staged as parsed JSON, not imported as EPUB.

Stopped preparation showed two retained sentences, one without word timing
([capture](prepared.png)). During silent playback the reading view painted a
green word mark on [“NASA”](state-1.png). On the next sentence, `FBI` was
underlined at sentence level and the reader displayed the
[word-timing-unavailable warning](state-2.png). The [recording](playback.mp4)
shows the transition and playback completion. The app process remained present
and the crash buffer was empty when sampled.

This verifies the displayed states for one synthetic fixture, not the acoustic
accuracy of word boundaries, pronunciation quality, general acronym coverage,
EPUB parsing, physical-device behavior or full reader parity. The final
sentence's lower content footer is partially clipped by the reading viewport in
the warning capture; further compact-layout UX review is needed. The emulator
and private ADB server were shut down afterward.
