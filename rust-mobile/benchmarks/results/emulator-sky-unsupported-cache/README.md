# Sky unsupported-transcript cache test

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
320 × 640 viewport and silent output ran the opt-in `diagnostic-sky-cache`
APK SHA-256 `001677ba38db2c699a8b7bc55534682bb2f47caf7747e25a623db56c4b72a4c4`.
Auto selected Sky with local eSpeak and the unsigned Android CTC model. The
synthetic parsed fixture was [`NASA speaks.`](../emulator-sky-model-load-recovery/unsupported-book.json),
whose acronym the transcript mapper rejects.

Stopped preparation displayed [one prepared and retained sentence](prepared.png).
Two playback attempts recorded [cache hits with zero word timings](cache-log.txt).
The silent [replay](replay.mp4) showed the explicit
[sentence-level timing warning](warning.png). The crash buffer was empty when
sampled. The cache diagnostic logs contain chapter, sentence and counts, not
the sentence text. The emulator and private ADB server were shut down after the
test; the normal APK was restored.

This demonstrates reuse and warning presentation for one fixture, not a
measured speedup, audible continuity, acoustic timing, process-lifecycle or
physical-device behavior. Cache identity and rejection-policy unit tests cover
additional cases; transient frontend and alignment failures are not admitted
under this fallback.
