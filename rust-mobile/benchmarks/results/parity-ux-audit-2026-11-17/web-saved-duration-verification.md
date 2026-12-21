# Browser chapter time from saved audio

November 19, 2026

The rebuilt browser now uses validated PCM frame counts from ready and saved sentences in its chapter clock, remaining time and held-seek estimate. It applies playback speed before rounding the displayed estimate. An evicted saved sentence falls back to the estimated pace when it has no working copy. The eviction check still reads keys only from IndexedDB.

The shared EPUB fixture reopened at sentence 3 of 13, 15%, with 11 ready and two saved. The two saved sentences ran for 18.0625 and 7.5 seconds at normal speed. Each ready sentence ran for 7.5 seconds. Both Chromium and Firefox reproduced the following readouts at 320 × 640 and 175% text.

| Check | Observed result |
| --- | --- |
| Chapter left at 1× | 1m 23s, up from the prior 55s estimate |
| Chapter left at 0.5× | 2m 45s |
| Chapter clock at 1× before eviction | 0:25 / 1:48 |
| Held seek to saved sentence 1 | Book left 3m 14s |
| Same held seek after another document evicted the saved audio | Book left 2m 58s, TTS 11/13, committed position at 15% |

The track kept the same bounds during eviction in both browsers. Chromium also confirmed that a paused seek replayed the saved word timing without synthesis. The oversized-sentence test used the known minimum plus ten ready seconds, then verified that seeking past the oversized sentence restored the regular estimate. [Chromium results](../../../target/web-saved-duration-clock/chromium.log) · [Firefox results](../../../target/web-saved-duration-clock/firefox/results.log) · [Held seek](../../../target/web-saved-duration-clock/chromium/held-backward-320.png) · [After eviction](../../../target/web-saved-duration-clock/chromium/evicted-while-held-320.png) · [Preparation regression](../../../target/web-saved-duration-clock/preload.log)

The chapter track, audio waits, word marks, stored speech replay, offline EPUB reopen and voice cache migration passed in Chromium. Eight focused Node test files passed. [Chapter timeline](../../../target/web-saved-duration-clock/timeline.log) · [Stored speech](../../../target/web-saved-duration-clock/reopen.log) · [Offline EPUB reopen](../../../target/web-saved-duration-clock/offline.log) · [Cache migration](../../../target/web-saved-duration-clock/service-worker.log) · [Node tests](../../../target/web-saved-duration-clock/unit.log)

The current Android APK remains at **9/10 on the emulator visual rubric**. ADB listed zero devices during this recheck. Full parity remains open, including Moto playback and accessibility, independent checks of word timing, and usability across desktop operating systems. [Android APK and visual checks](android-saved-duration-verification.md) · [Cross-platform parity audit](parity-recheck-2026-11-19.md)
