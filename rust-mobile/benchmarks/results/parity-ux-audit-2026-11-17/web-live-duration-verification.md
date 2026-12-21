# Browser chapter time during live speech preparation

November 19, 2026

The browser estimates the chapter clock from queued audio as well as saved and retained audio. If the rendered prefix of a sentence already exceeds its estimated length, the reader shows a minimum instead of a predicted finish. As soon as the full sentence is queued, it uses the complete frame count, even when the sentence exceeds the replay cache. Stop or a new seek clears the previous queue’s measurements. Time follows the audio clock, which excludes time spent paused or waiting for output.

## Matched browser tests

Both browsers used a 320 × 640 reader at 175% text. The tests supplied controlled PCM and advanced the audio clock directly.

| Browser and scenario | Observed result |
| --- | --- |
| Chromium, the selected sentence had an 88-second prefix queued | Prior build estimated 1m 5s for the chapter. Updated build showed at least 1m 28s on the chapter clock and in the held seek. The track stayed fixed at 0%. |
| Chromium, all 129 seconds of the same sentence queued, 84 seconds played | Updated build showed 1m 45s left, with the chapter clock at 1:24 / 3:09 and no retained cache entry. Stop restored the ordinary estimate. |
| Firefox, paused held seek with word highlighting enabled | The preview and slider description both increased from at least 12s to at least 13s as another buffer queued. Committed position, track bounds and 0/13 TTS coverage stayed fixed. |
| Firefox, full 20-second sentence queued while paused | The estimated chapter time returned to 4m 20s, TTS rose to 1/13, and resuming showed the expected first-word highlight. |

[Chromium baseline](../../../target/web-live-duration-clock/baseline.log) · [Chromium results](../../../target/web-live-duration-clock/current.log) · [Chromium held seek](../../../target/web-live-duration-clock/current/live-long-sentence-held-320.png) · [Firefox results](../../../target/web-live-duration-clock/firefox/results.log) · [Firefox held seek](../../../target/web-live-duration-clock/firefox/paused-held-320.png) · [Firefox active word](../../../target/web-live-duration-clock/firefox/resumed-word-320.png)

Chromium also passed the cache eviction, preparation retry, offline EPUB and cached-voice migration checks. Local Leokani preserved timed highlights on either side of an unsupported token. The Web Audio live-rate fixture kept a single context and measured zero silent frames between its two test sentences. Eight focused Node test files passed. [Saved audio](../../../target/web-live-duration-clock/saved.log) · [Preparation](../../../target/web-live-duration-clock/preload.log) · [Offline EPUB](../../../target/web-live-duration-clock/offline.log) · [Voice cache migration](../../../target/web-live-duration-clock/service-worker.log) · [Local Leokani](../../../target/web-live-duration-clock/leokani.log) · [Live-rate audio](../../../target/web-live-duration-clock/live-rate.log) · [Node tests](../../../target/web-live-duration-clock/unit.log)

The latest Android APK remains at 9/10 on the emulator visual rubric. ADB listed zero attached devices. Physical Moto playback, listening, independent word-boundary labels and the remaining platform parity checks are open. [Android verification](android-saved-duration-verification.md) · [Cross-platform audit](README.md#remaining-gates)
