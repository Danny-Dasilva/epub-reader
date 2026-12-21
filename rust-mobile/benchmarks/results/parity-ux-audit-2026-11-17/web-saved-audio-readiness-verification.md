# Web saved audio in chapter readiness

November 19, 2026

The rebuilt web reader includes confirmed saved audio in TTS coverage while stopped, playing, or paused on a sentence-level voice. The queue shows saved sentences beside the count ready to play from memory or already queued. The seek preview identifies a saved sentence by name, including when the track still paints that part of the chapter as passed. [Stopped chapter](../../../target/web-saved-readiness/web-resumed-preparation-disk/stopped-320.png) · [Paused chapter](../../../target/web-saved-readiness/web-resumed-preparation-disk/paused-saved-320.png) · [Held backward seek](../../../target/web-saved-readiness/web-resumed-preparation-disk/held-backward-320.png)

## Cache pressure at 320 × 640 and 175% text

The test used the same 13-sentence EPUB, 8 MiB working cache, real IndexedDB, and controlled PCM and word timings. The reader reopened at sentence 3 of 13 and 15% in each comparison.

| Condition | Queue | TTS coverage | Seek preview for sentence 1 |
| --- | --- | --- | --- |
| Previous reader with all saved records present | 11 ready · 2 prepared earlier | 11/13 (85%) | Passed |
| Updated reader with all saved records present | 11 ready · 2 saved | 13/13 (100%) | Saved audio |
| Updated reader after eviction in another tab | 11 ready · 2 prepared earlier | 11/13 (85%) | Passed |

Chromium restored all 13 records after reload. From paused playback, it held the old playhead and ready counts during a backward seek. Releasing the seek played the saved first sentence, highlighted “Chapter,” and issued no new synthesis request. In a separate held preview, another tab displaced the saved records at the normal 32 MiB limit. The preview and TTS count updated in place. The committed sentence stayed at 15%. Index refreshes queried record keys without copying PCM. [Previous run](../../../target/timeline-visual-parity/web-resumed-preparation-disk/final.log) · [Previous screenshot](../../../target/timeline-visual-parity/web-resumed-preparation-disk/stopped-320.png) · [Current Chromium run](../../../target/web-saved-readiness/web-resumed-preparation-disk/final.log) · [Word highlight after seek](../../../target/web-saved-readiness/web-resumed-preparation-disk/saved-word-320.png) · [Held preview after eviction](../../../target/web-saved-readiness/web-resumed-preparation-disk/evicted-while-held-320.png)

Firefox 160 reproduced the saved-audio count and the eviction update from a separate document using controlled PCM. A separate run with real local Leokani prepared all 13 sentences, reopened at 15% during a simulated server outage, and resumed with “This” highlighted. [Firefox cache pressure](../../../target/web-saved-readiness/firefox/pressure.log) · [Firefox real narration](../../../target/web-saved-readiness/firefox/test.log)

Thirteen Chromium checks passed across the main and isolated runs. The keyboard import case timed out in one headless run and passed on its own. The v164 shell reads the v3 IndexedDB schema and `pcm-v1` records. [Browser runs](../../../target/web-saved-readiness) · [Keyboard import rerun](../../../target/web-saved-readiness/web-library-navigation/retry.log)

Android’s 9/10 visual score comes from the preceding 31-check run on the signed APK. ADB listed zero physical devices. Full parity, equivalent live Android and Linux saved-audio readouts, and independent word timing on the phone remain open. [Android score and test scope](android-saved-audio-readiness-verification.md)
