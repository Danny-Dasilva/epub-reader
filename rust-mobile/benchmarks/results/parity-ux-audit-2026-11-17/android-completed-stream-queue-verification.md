# Android queue counts for streamed sentences

The original web reader's TTS count includes ready, playing and played sentences. Android already used the same categories, but the queue only recognized complete individual buffers and audio fully submitted to AudioTrack. A sentence could finish rendering across multiple buffers and still show as **Preparing** while those buffers waited for output.

Android now marks a streamed sentence as queued when the handoff accepts its last chunk. Until then, initial chunks leave the sentence in its preparing or partly sent state. The ready count combines the queue and retained audio by sentence, and the history still reports how many sentences have been prepared over the session.

## Paused playback and seek

Both diagnostic builds played the same three-sentence fixture at 2× on a four-CPU Android 15 emulator with ARM64 translation, 320 × 640 dp and 175% system text. Playback started from two cached sentences and paused at sentence 1 of 3 and 0%. Leokani rendered the 196-word third sentence across three chunks while playback stayed paused.

| Readout | While sentence 3 was preparing, both builds | Fully prepared, previous | Fully prepared, updated |
| --- | --- | --- | --- |
| Prepared so far | 2/3 | 3/3 | 3/3 |
| Retained | 2 | 2 | 2 |
| Queued | 1 | 1 | 2 |
| Ready ahead | 1 | 1 | 2 |
| TTS | 2/3 | 2/3 | 3/3 |

The held preview for sentence three changed from **Preparing** to **Queued**. The visible track, counts and accessibility description agreed, and the held preview and its cancellation kept the playhead at sentence 1 and 0%. Resume completed both runs at 100% with zero measured AudioTrack underruns. The streamed sentence contained 1,375,200 PCM samples and 196 word intervals. Both runs matched those hashes and submitted 1,512,480 frames with the same segment offsets and lengths. [Previous held preview](../../../target/android-stream-queue-parity/matched-before/held.png) · [Updated held preview](../../../target/android-stream-queue-parity/matched-after/held.png) · [Paused and resumed test output](../../../target/android-stream-queue-parity/playback.log) · [Counts, hashes and frame offsets](../../../target/android-stream-queue-parity/metrics.json)

All 45 focused Rust queue and timeline tests passed. The standard build reused the shared Cargo target. Its APK SHA-256 is `26a9f8f83a7e8424f76d38d82ce0827bed4813a2ecb4e6305297a02fd0b494d6`. The package passed v2 and v3 signing, 16 KiB ZIP alignment and staged-asset checks. The ARM64 no-default-features check passed. [Signed APK](../../../target/android-stream-queue-parity/app-debug.apk) · [Rust tests](../../../target/android-stream-queue-parity/queue-tests.log) · [Package checks](../../../target/android-stream-queue-parity/standard-package.log) · [ARM64 check](../../../target/android-stream-queue-parity/no-default-check.log)

The same standard APK scored **9/10 on the Android emulator visual rubric**. It passed 20 portrait, eight landscape and three shared EPUB cases. At 320 dp and 175% text, the track kept the playhead and queue visible during seeks, with all seven controls on one row. The reading area was 374 dp at rest and 218 dp with Details open. Typography and contrast, track clarity, reading space and controls each scored 2/2. Consistency with the original scored 1/2 because transport and cache readouts still differ. [Portrait output](../../../target/android-stream-queue-parity/score-portrait.log) · [Landscape output](../../../target/android-stream-queue-parity/score-landscape.log) · [Shared EPUB output](../../../target/android-stream-queue-parity/score-shared.log)

Four Continue reading cases passed on the same APK. Opening the saved position was silent. Both manual Play and automatic Resume at 1× matched their reference sentence transitions with zero added samples at all four joins. The Android test crash buffers were empty, and ADB listed no physical devices. Moto performance, physical listening, independent word timing and full cross-client parity remain open. [Continue reading output](../../../target/android-stream-queue-parity/digital.log) · [Waveform matches](../../../target/android-stream-queue-parity/digital/results.json)
