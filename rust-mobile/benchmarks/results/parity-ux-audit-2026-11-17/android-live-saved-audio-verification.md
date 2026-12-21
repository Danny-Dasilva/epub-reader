# Android saved audio during playback

November 19, 2026

The Android chapter track now keeps saved audio in TTS coverage while playing or paused. The queue still shows audio already buffered for playback. Held seeks identify saved sentences behind the playhead, and the track keeps the committed position. The preparation and playback workers share bounded file metadata for the open book. The active model, generation speed and alignment mode determine which records count. Metadata checks run in the background, and a record enters the inventory after a successful write or validated read.

## Cache pressure

Both Android 15 diagnostic builds used the same 24-sentence fixture at 320 × 640 dp and 175% text, local Leokani, half-speed playback, and 256 KiB each for the working and temporary audio caches. The saved-audio disk limit was the standard limit.

| State | Position | Previous coverage | Updated coverage | Updated detail |
| --- | ---: | ---: | ---: | --- |
| Stopped | 50% | 24/24 | 24/24 | 3 ready from here, 21 saved |
| Playing | 63% | 12/24 | 24/24 | 8 ready ahead, 13 saved |
| Paused | 63% | 11/24 | 24/24 | 7 ready ahead, 1 partly sent, 12 saved |

The saved files kept the same digests, sizes and modification times through Play and Pause. [Previous pressure run](../../../target/user-parity-ux-verify/android-pressure.log) · [Updated pressure run](../../../target/android-live-saved-readiness/android-pressure.log) · [Paused reader](../../../target/android-live-saved-readiness/after/paused-saved-status.png)

A held seek to sentence 1 said **Saved audio**. Moving the saved files out of the cache changed the preview to **Passed** and coverage to 11/24. The playhead stayed at 63% with seven queued and one partly sent. Cancelling the gesture kept playback paused. [Held seek with saved audio](../../../target/android-live-saved-readiness/after/paused-held-saved.png) · [Held seek after eviction](../../../target/android-live-saved-readiness/after/paused-held-evicted.png)

At 320 dp and 175% text, removing the saved-count row shortened the footer during the held seek. The track moved down 28 dp while the preview stayed active. [Before eviction](../../../target/android-live-saved-readiness/after/paused-held-saved.png) · [After eviction](../../../target/android-live-saved-readiness/after/paused-held-evicted.png)

## Signed app

The signed APK uses the existing packaged assets, passed v2 and v3 signature checks and 16 KiB ZIP alignment, and has SHA-256 `ab09d468c9b81b20dfcd3272520de6b5a227542528a61dbb588736f4ea4a817f`. All 108 host timeline checks and the ARM64 release check without default features passed. [Signed APK](../../../target/android-live-saved-readiness/app-debug.apk) · [Packaging](../../../target/android-live-saved-readiness/android-package.log) · [Host checks](../../../target/android-live-saved-readiness/timeline-tests.log) · [ARM64 check](../../../target/android-live-saved-readiness/no-default-release-check.log)

The standard APK scored **9/10 on the emulator visual rubric** and passed 20 portrait, eight landscape and three shared-EPUB checks. The 320 dp portrait case at 175% text retained 374 dp of reading area with Details closed and 218 dp with Details open. The 375 dp paused backlog still left 147 dp. The same-book Android and original web views both showed 15% on the matching sentence. Differences in heading and control spacing and track colors account for the point off. [Rubric and original comparison](android-first-parity-verification.md) · [Portrait checks](../../../target/android-live-saved-readiness/android-portrait.log) · [Landscape checks](../../../target/android-live-saved-readiness/android-landscape.log) · [Shared EPUB checks](../../../target/android-live-saved-readiness/android-shared.log)

The audio capture from the signed APK added zero frames at four measured sentence joins. The four Continue reading checks passed. [Audio tests](../../../target/android-live-saved-readiness/android-digital.log) · [PCM comparison](../../../target/android-live-saved-readiness/android-digital-analysis.log)

Local ADB listed zero physical devices. Moto speaker listening, hardware interaction and independently measured word-to-audio accuracy remain open. [ADB output](../../../target/android-live-saved-readiness/physical-adb.log)
