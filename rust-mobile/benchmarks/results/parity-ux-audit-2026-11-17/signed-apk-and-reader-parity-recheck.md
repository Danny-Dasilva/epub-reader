# Signed Android APK and reader parity recheck

November 19, 2026

The signed Android APK scored **9/10 on the emulator visual rubric**. All 31 visual checks passed, including 20 portrait checks, eight landscape checks and three checks on the shared EPUB and its typography fixtures. The same APK passed four additional Continue reading and audio checks. Its SHA-256 is `55122056f6e95568927bdfa18990949064ad41ba84b3c99ea749b77f9b767cce`. APK v2 and v3 signing, 16 KiB ZIP alignment and staged asset checks passed. Full functionality parity and an overall usability score remain open. [Signed APK](../../../target/android-resumed-disk-parity/app-debug.apk) · [Package verification](../../../target/verify-parity-current/android-signing.log)

## Android visual score

| Criterion | Score | Result |
| --- | ---: | --- |
| Reading typography and contrast | 2/2 | The original and Android captures used `#0a0a0a` for the dark page and `#e5e5e5` for prose, a 15.72:1 contrast ratio. The active-word outline measured 5.00:1 against the page. |
| Chapter track clarity | 2/2 | Touch and keyboard previews matched. Cancel and Escape preserved the playhead. Release committed the requested sentence. Home and End reached the chapter boundaries. The live queue stayed visible during landscape seeks and while scrolling Details. |
| Reading space | 2/2 | At 320 × 640 dp and 175% system text, stopped playback left 374 dp for prose with Details closed and 218 dp with it open. At 375 dp the paused backlog case left 147 dp. |
| Controls | 2/2 | All seven controls fit on one row at 320 dp with targets at least 44 × 52 dp. Chapter navigation, speed and Settings passed. |
| Consistency with the original | 1/2 | Both readers showed 15% at the first prose sentence of the shared EPUB. The chapter heading, transport spacing, track fills and cache labels still differ. |

[Portrait checks](../../../target/verify-parity-current/android-portrait.log) · [Landscape checks](../../../target/verify-parity-current/android-landscape.log) · [Shared book checks](../../../target/verify-parity-current/android-shared.log) · [Original browser capture](../../../target/verify-parity-current/original-artifacts/parity-playback-visual-ori-53b27--the-shared-comparison-EPUB-chromium/original-web.png) · [Android active word](../../../target/verify-parity-current/score-shared/shared/active.png)

## Playback and preparation

The signed APK used real local Leokani on Android 15. The Quiet Open capture contained zero PCM frames. Manual Play and Resume audio each played the saved five-sentence fixture from sentence three through the end. Comparing the captured output to isolated renders with their normal punctuation pauses found **zero additional frames across all four measured joins**. [Continue reading checks](../../../target/verify-parity-current/android-digital.log) · [Digital comparison](../../../target/verify-parity-current/android-digital-analysis.log)

The rebuilt browser passed 21 Chromium scripts covering loading, timeline and queue, recovery, navigation, Settings chapters, library and search, sleep, playback speed, formatting, follow mode, alignment feedback, and offline use. Firefox 160 with real local Leokani prepared 13 sentences at 320 × 640. With the server offline, it reopened at 15%, restored 11 ready and highlighted “This” when narration resumed. [Chromium runs](../../../target/web-resumed-disk-parity) · [Firefox results](../../../target/web-resumed-disk-parity/firefox/current-offline.log) · [Offline replay](../../../target/web-resumed-disk-parity/firefox/current-offline-restore.png)

Chromium compared the same EPUB before and after the browser cache change at 320 × 640 and 175% text with controlled PCM and word timings. At the same 15% playhead, both runs kept 11 ready in the 8 MiB live cache. The previous build left two earlier sentences unprepared. The updated build saved both to IndexedDB and restored all 13 records after reload. Holding a backward seek preserved the playhead and queue. Releasing it played the saved first sentence and highlighted “Chapter” without new synthesis. The storage test filled the 32 MiB saved cache and confirmed that an additional earlier write left existing audio in place. [Previous run](../../../target/web-resumed-disk-parity/before.log) · [Updated run](../../../target/web-resumed-disk-parity/after.log) · [Held backward seek](../../../target/web-resumed-disk-parity/after/held-backward-320.png) · [Saved word highlight](../../../target/web-resumed-disk-parity/after/saved-word-320.png) · [Cache limit test](../../../target/web-resumed-disk-parity/web-prepared-audio-reopen/test.log)

Linux passed 268 tests, with 14 ignored. In the live Leokani test, the stopped reader at 46% showed four ready and nine prepared earlier. It reopened the same 13 saved records in 0.492 s and played the backward seek with a word highlight without loading ONNX Runtime. [Linux tests](../../../target/verify-parity-current/linux-rust.log) · [Linux reader test](../../../target/verify-parity-current/linux/test.log)

The original reader passed 37 Chromium cases across the full and focused reruns. Four cases skipped when speech did not start in headless Chromium. The far-ahead seek test now follows the clicked sentence by ID. The diagnostic showed `sentence-11` receiving the click and becoming active, then `sentence-12` moving into the same list index. The word markup test now waits for the named fixture sentence to mount and checks its nine words. [Full rerun](../../../target/verify-parity-current/original-final.log) · [Focused rerun](../../../target/verify-parity-current/original-format-rerun.log) · [Clicked sentence trace](../../../target/verify-parity-current/original-far-seek.log)

Local ADB listed zero physical devices. Phone listening, independently annotated word boundaries, TalkBack, and compatibility on Safari, Windows and macOS remain unverified. The original reader offers Sky v3, while the signed Android playback checks here used Leokani.
