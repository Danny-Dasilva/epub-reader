# Android chapter time for fully queued narration

Android now records the duration of a streamed Leokani sentence when its final chunk enters the playback queue. It measures the queued audio after the ordinary quiet-tail trim. The duration becomes available to the book estimate, the chapter clock and held seek previews, including when playback is paused.

## Paused chapter comparison

Two diagnostic builds played the same four-sentence fixture at 1.05× generation and 2× playback. The test used a four-CPU Android 15 emulator with ARM64 translation, 320 × 640 dp and 175% system text. Playback paused on sentence 1 at 0% while the 196-word third sentence rendered across three chunks. Both builds showed a lower bound while rendering continued, then reached TTS 4/4 and three sentences queued ahead while still paused.

| Once the queue was ready | Previous build | Updated build |
| --- | --- | --- |
| Book left at the paused playhead | At least 31 s | About 33 s |
| Chapter clock | ~0:00 / ≥0:31 | ~0:00 / ~0:33 |
| Held seek preview for sentence 3 | At least 29 s left | About 30 s left |

The held seek and its cancellation preserved both the 0% playhead and the three-item queue. Resume completed both runs at 100%. The model generated 1,375,200 frames for sentence three in both runs. Both applied the same 1,320-frame quiet-tail trim and submitted 1,373,880 frames for that sentence. The updated build published that frame count before sentence three reached AudioTrack. Both runs had identical PCM and 196 word-interval hashes, identical submission offsets, and zero measured AudioTrack underruns. [Previous Details](../../../target/android-queued-duration-parity/matched-before/clock.png) · [Updated Details](../../../target/android-queued-duration-parity/matched-after/clock.png) · [Updated held seek](../../../target/android-queued-duration-parity/matched-after/held.png) · [Runtime checks](../../../target/android-queued-duration-parity/playback.log) · [Frame and duration comparison](../../../target/android-queued-duration-parity/metrics.json)

A separate check scrolled the clock fully into view using the chapter statistics' accessibility scroll action at 320 × 640 dp and 175% system text. The clock measured 134 × 36 dp within the 288 × 112 dp statistics viewport. The 0% playhead, book estimate, queue and playback controls stayed visible. [Visible chapter clock](../../../target/android-queued-duration-parity/visible-clock/matched-after/clock.png) · [Scroll test output](../../../target/android-queued-duration-parity/visible-clock/playback.log)

All 18 duration and clock tests passed. The standard APK SHA-256 is `e43ec40ffc86fe6c0e019a9401c5a46729c32c205d6a68df8618873317f39bac`. The package passed v2 and v3 signing, 16 KiB ZIP alignment and staged-asset checks. The ARM64 no-default-features check passed. The builds used the shared Cargo target. [Signed APK](../../../target/android-queued-duration-parity/app-debug.apk) · [Clock tests](../../../target/android-queued-duration-parity/pace-tests.log) · [Package checks](../../../target/android-queued-duration-parity/standard-package.log) · [ARM64 check](../../../target/android-queued-duration-parity/no-default-check.log)

The same standard APK scored **9/10 on the emulator visual rubric**. All 20 portrait, eight landscape and three shared EPUB checks passed. At 320 dp and 175% text, all seven controls fit on one row, with 374 dp of reading space stopped and 218 dp with Details open. The shared EPUB opened at the original reader's 15% position. Typography and contrast, track clarity, reading space and controls each scored 2/2. Consistency with the original scored 1/2 because transport and cache readouts still differ. [Portrait output](../../../target/android-queued-duration-parity/score-portrait.log) · [Landscape output](../../../target/android-queued-duration-parity/score-landscape.log) · [Shared EPUB output](../../../target/android-queued-duration-parity/score-shared.log)

All four Continue reading cases passed on the standard APK. Quiet Open produced zero PCM frames. Manual Play and automatic Resume at 1× matched their isolated reference sentences and their normal pauses, with zero extra samples at all four measured joins. ADB listed zero physical devices. Moto validation, physical listening, independent word timing and full cross-client parity remain open. [Continue reading output](../../../target/android-queued-duration-parity/digital.log) · [Waveform matches](../../../target/android-queued-duration-parity/digital/results.json)
