# Chapter Details parity

## Android

The compact chapter header uses the original reader's chevron pattern. The full row opens and closes Details. At 320 × 640 and 175% system text size, the standard emulator build displayed **Chapter 100% · 24/24** and **TTS: 24/24 (100%)** above the playback controls. The accessibility check confirmed a 44 dp Details target, a 48 dp Play target and the complete position in the expanded Details label. The Android 15 emulator used local Leokani. Its crash buffer stayed empty. [Original toggle](../../../../src/components/TimelineStats.tsx#L72) · [Earlier clipped header](../android-tts-coverage/played.png) · [Completed chapter](android-completed.png) · [Android test result](android-test.txt)

The standard ARM64 build and the no-default-features check passed. The APK passed archive, v2 signature and packaged native library checks. [APK checksum](android-apk.sha256)

## Web

The rebuilt web reader now shows the original whole-chapter TTS count and percentage in Chapter Details. It combines cached audio, fully scheduled audio, the currently presented sentence and completed playback by sentence identity. On the Chromium fixture, a waiting partially scheduled sentence left the TTS figure at zero until full audio was available. After stopping, the figure was **13/13 (100%)** with 12/13 cached and the uncached first sentence confirmed played. A separate stopped-preparation test verified **1/13 (8%)** while the second sentence was being prepared. [Web Details during playback](web-tts.png) · [Timeline assertions](../../../apps/web/test-timeline-reader.mjs) · [Preparation assertions](../../../apps/web/test-preload-reader.mjs) · [Chromium runs](web-tests.txt)
