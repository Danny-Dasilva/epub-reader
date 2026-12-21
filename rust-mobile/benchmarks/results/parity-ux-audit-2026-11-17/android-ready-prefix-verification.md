# Android playback while a later sentence is preparing

The original player can start cached speech while it prepares later sentences. The Android baseline could hold that speech until the preloader finished a later multi-chunk sentence. Play now uses the existing long-sentence handoff policy for both the selected sentence and a later sentence preceded by a verified cached prefix. Short synthesis and a final chunk can still finish through the existing handoff.

## Playback comparison

Both diagnostic builds ran on the same four-CPU Android 15 emulator with ARM64 translation and muted output. The app data and models were reset between runs. Play was tapped as preparation began for sentence three. Sentences one and two were already ready. The third sentence comprised 672 words and ran at 1.05× generation speed and 2× playback.

| Measurement | Baseline | Updated |
| --- | ---: | ---: |
| Play to first AudioTrack write | 44.317 s | 0.238 s |
| Play to output beginning for sentence three | 52.942 s | 10.809 s |
| Test poll start to chapter completion | 155.875 s | 133.870 s |
| Visible audio waits | 1 | 5 |
| Last sampled AudioTrack underrun count | 1 | 6 |

Both builds reached 100% with empty crash buffers. The first two cached clips and the streamed third sentence matched their PCM and word-interval hashes across builds. The long sentence contained 4,684,200 PCM samples and 672 word intervals. The output trace had the same frame offsets and segment lengths across all 13 sentences. That comparison covers queued audio data and model timings in this fixture. [Comparison log](../../../target/android-ready-prefix-recheck/matched.log) · [Frame offsets and hashes](../../../target/android-ready-prefix-recheck/metrics.json)

The updated reader showed **Waiting for audio** at sentence 2 of 13 and 8%, with zero queued, TTS 2/13 and sentence 3 preparing. It advanced to sentence 3 and 15% once that audio arrived. The stress run stalled four additional times inside sentence 3. The visible estimate of about six seconds understated the remaining time while the long sentence was still generating. The complete sentence contained about 98 seconds of PCM at 2×. The recovery capture shows the playhead on sentence three and an active word. Physical listening and independently annotated word boundaries remain open. [Active word after recovery](../../../target/android-ready-prefix-recheck/active-long-after-ready-prefix.png)

## Build verification

The standard APK was built twice offline with the same SHA-256, `36793f796a3080cbe7d2d9d79e6dfa362bfae284d5d9589dc3ab698a6cf4d645`. It passed v2/v3 signing, 16 KiB ZIP alignment and exact staged-asset checks. The ARM64 no-default-features check and all seven handoff policy tests passed. The runs reused the Cargo target, and the private emulator disks were backed by RAM. ADB listed no physical Moto. [Signed APK](../../../target/android-ready-prefix-recheck/app-debug.apk) · [Build verification](../../../target/android-ready-prefix-recheck/final-package.log) · [ARM64 check](../../../target/android-ready-prefix-recheck/no-default-check.log)

The standard APK scored **9/10 on the Android emulator visual rubric**. It passed 20 portrait, eight landscape and three shared-book checks with empty crash buffers. All 14 seek previews matched their targets. At 320 dp and 175% text, the seven controls fit with hit areas of at least 44 × 52 dp, and the reading area measured 374 dp stopped and 218 dp with Details open. The shared EPUB reopened at the original reader's 15% position. Typography and contrast, timeline clarity, reading space and controls each scored 2/2. Visual consistency scored 1/2 because transport and cache readouts still differ. [Portrait output](../../../target/android-ready-prefix-recheck/score-portrait.log) · [Landscape output](../../../target/android-ready-prefix-recheck/score-landscape.log) · [Shared-book output](../../../target/android-ready-prefix-recheck/score-shared.log) · [Shared-book active word](../../../target/android-ready-prefix-recheck/score-shared/shared/active.png)

A separate digital test on the same standard APK passed all four Continue reading cases. Open book restored the saved third sentence and produced zero PCM frames before manual Play. Both manual Play and Resume at 1× played sentences three through five in order. Each of the two joins in each capture added zero samples relative to isolated Leokani references with the normal pause policy. [Continue reading output](../../../target/android-ready-prefix-recheck/digital.log) · [Waveform matches](../../../target/android-ready-prefix-recheck/digital/results.json)
