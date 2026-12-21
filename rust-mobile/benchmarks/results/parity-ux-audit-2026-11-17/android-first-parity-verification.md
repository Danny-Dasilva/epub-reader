# Android-first reader parity recheck

November 19, 2026

The signed Android APK earned **9/10 on the emulator visual rubric**. The original browser, rebuilt browser, Android and Linux passed the sampled chapter navigation, track and queue workflows. Full functionality parity remains open. The audit reused the signed APK and existing build artifacts. APK SHA-256 `833c9a312706fd7a29c4862c938b600cff47e1fe11f2dbb66dd8b37af20981ec` passed v2 and v3 signature checks and 16 KiB ZIP alignment. [Signed APK](../../../target/saved-readiness-parity/app-debug.apk) · [Signature and alignment results](../../../target/user-parity-ux-verify/android-signing.log)

## Android visual rubric

| Criterion | Score | Observation |
| --- | --- | --- |
| Reading and contrast | 2/2 | The dark page color was `#0a0a0a` in both captures. On Android, prose contrast against that page was 15.72:1 and the active-word outline measured 5.00:1. |
| Chapter track and seek | 2/2 | Touch preview, cancel, release, Home and End passed. A paused landscape seek kept the committed position and live queue visible. |
| Reading space | 2/2 | At 320 × 640 dp and 175% text, the reading area was 374 dp with Details closed and 218 dp with Details open. The 375 dp paused backlog case left 147 dp. |
| Controls | 2/2 | All seven transport controls fit in one row at 320 dp with tap targets of at least 44 × 52 dp. Chapter navigation, speed and Settings were reachable. |
| Consistency with the original | 1/2 | Both readers showed 15% on the same sentence of the same EPUB. Header and heading spacing, track colors and control geometry still differ. |

Android 15 passed 20 portrait, eight landscape and three shared-EPUB checks. The seven visual test crash logs were empty. The same-book comparison used mocked narration in the original and local Leokani on Android. [Portrait results](../../../target/user-parity-ux-verify/android-portrait.log) · [Landscape results](../../../target/user-parity-ux-verify/android-landscape.log) · [Shared EPUB results](../../../target/user-parity-ux-verify/android-shared.log) · [Original capture](../../../target/user-parity-ux-verify/original-artifacts/parity-playback-visual-ori-53b27--the-shared-comparison-EPUB-chromium/original-web.png) · [Android capture](../../../target/user-parity-ux-verify/score-shared/shared/active.png)

## Functionality

- The original passed all 19 sampled Chromium cases. The rebuilt browser passed three scripts covering chapter position and timing, live queue, navigation, short landscape, touch seek and saved-audio recovery. A second document displaced saved records while a seek was held. The current position stayed at 15%. [Original results](../../../target/user-parity-ux-verify/original.log) · [Rebuilt browser results](../../../target/user-parity-ux-verify/web.log)
- At 320 px on Linux, real Leokani replayed saved audio and restored the word highlight. A second window evicted cache entries while the first stayed paused at 46%. The first window kept four ready ahead, and its held seek reflected the decrease in coverage from 13/13 to 10/13. [Linux results](../../../target/user-parity-ux-verify/linux.log)
- Four Continue reading audio checks passed on the signed Android APK. Two playback paths each crossed two saved-position sentence joins. All four measured joins added zero frames relative to the isolated Leokani reference with its normal punctuation pauses. The Android timeline host suite passed 108 tests. [Audio comparison](../../../target/user-parity-ux-verify/android-digital-analysis.log) · [Timeline tests](../../../target/user-parity-ux-verify/android-timeline.log)

## Android saved-audio gap

A separate diagnostic build reduced the working and temporary audio queues to 256 KiB each. At 50% with playback stopped, the chapter showed three ready, 21 saved, and TTS 24/24. The held backward seek identified saved audio and left the committed position at 50%. At 63% during playback, the saved count disappeared and coverage showed 12/24. Pausing kept the committed position at 63% and showed coverage of 11/24. The cache still had all 24 records. Chromium and Linux displayed saved readiness during pause in their corresponding pressure tests. [Pressure results](../../../target/user-parity-ux-verify/android-pressure.log) · [Stopped seek](../../../target/user-parity-ux-verify/after/held.png) · [Playing](../../../target/user-parity-ux-verify/after/playing-saved-status.png) · [Paused](../../../target/user-parity-ux-verify/after/paused-saved-status.png)

Local ADB listed zero physical devices. The score covers the emulator visual rubric. Moto interaction, TalkBack, speaker listening, measured word-to-audio sync against independent annotations, and usability with readers remain open. [ADB output](../../../target/user-parity-ux-verify/physical-adb.log)
