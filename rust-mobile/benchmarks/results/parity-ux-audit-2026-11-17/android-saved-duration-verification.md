# Android remaining time from saved audio

November 19, 2026

Android now includes the duration of verified saved speech in its current remaining time and held-seek estimate. The calculation uses the same duration ledger for the working cache and saved audio, so a sentence present in both contributes once. Saved records remain scoped to the active voice, generation speed and alignment configuration. The calculation uses metadata from successful reads or writes in the background.

## Matched cache-pressure comparison

The Android 15 tests used a 24-sentence, one-chapter fixture at 320 × 640 dp and 175% text, half-speed playback, real local Leokani, and 256 KiB each for the working and temporary caches. Sentence 17 was a 9.975-second utterance at normal speed. Both builds prepared all 24 sentences, with three ready in the working cache and 21 saved. The chapter reopened at sentence 13 and 50%.

| Readout at the same playhead | Prior build | Updated build | From prepared PCM |
| --- | ---: | ---: | ---: |
| Book left from sentence 13 | ~26s, rough | ~44s | 44s |
| Book left after held seek to sentence 17 | ~17s | ~36s | 36s |

The PCM comparison summed frame counts from all 24 validated reads at the staged playback speed and rounded up to whole seconds. The saved-file digests remained the same after restart within each run. Removing the files during the held seek dropped coverage to 3/24, returned the time at the playhead to the rough 26-second estimate, and changed the preview from **Saved audio** to **Prepared earlier**. The track and the 50% committed position stayed fixed. After restoring the files, Play and Pause both reported TTS 24/24 with the long sentence ahead. [Prior run](../../../target/android-saved-duration-clock/baseline.log) · [Updated run and measured PCM](../../../target/android-saved-duration-clock/candidate.log) · [Prior seek](../../../target/android-saved-duration-clock/baseline/held.png) · [Updated seek](../../../target/android-saved-duration-clock/candidate/held.png) · [Eviction](../../../target/android-saved-duration-clock/candidate/held-after-eviction.png) · [Paused after restore](../../../target/android-saved-duration-clock/candidate/paused.png)

The initial 375 dp portrait run showed that giving the saved count a separate row could increase the paused summary to 112 dp at 175% text. The update places TTS, ready and saved counts on one wrapping row. The diagnostic paused view with seven ready ahead and 12 saved measured 84 dp. [Initial portrait result](../../../target/android-saved-duration-clock/first-android-portrait.log) · [Updated saved queue at 375 dp](../../../target/android-saved-duration-clock/candidate/paused-375.png)

The original Chromium reader passed four focused queue, chapter progress and Details checks. Its remaining-time workflow uses the observed reading pace. [Original test output](../../../target/android-saved-duration-clock/original.log) · [Original time estimates](../../../../src/hooks/useTimeEstimation.ts)

## Browser word highlight during an audio wait

The rebuilt browser could show **Waiting for audio** before the independent word-highlight timer cleared the previous word. A Chromium test held the highlight timer after marking a word and advanced the output clock past the buffer. The prior reader still had a highlight when it announced the wait. The updated reader clears it during the same update and shows the next sentence's highlight when audio returns. Chromium also passed the landscape, offline reader and service-worker checks. Firefox 160 with local Leokani and muted output reproduced the wait and recovery at 640 × 210 and 175% text. [Prior Chromium result](../../../target/android-saved-duration-clock/web-highlight-baseline/test.log) · [Updated browser results](../../../target/android-saved-duration-clock/web-fixed.log) · [Firefox results](../../../target/android-saved-duration-clock/firefox-drain/test.log) · [Firefox capture](../../../target/android-saved-duration-clock/firefox-drain/firefox-640-waiting.png)

## Signed APK

The updated APK has SHA-256 `0fa86eb2e4e025f565f8d9fd1271cc3e8363d49f3171477a5194fab6960fec9e`. V2 and v3 signatures, the 16 KiB package alignment and staged asset checks passed. The ARM64 release check without default features and all 108 host timeline tests passed. [Signed APK](../../../target/android-saved-duration-clock/app-debug.apk) · [Package checks](../../../target/android-saved-duration-clock/android-package.log) · [ARM64 check](../../../target/android-saved-duration-clock/no-default-release-check.log) · [Timeline tests](../../../target/android-saved-duration-clock/timeline-tests.log)

The final APK scored **9/10 on the emulator visual rubric**. It passed 20 portrait, eight landscape and three shared-EPUB checks. At 320 dp and 175% text, the stopped reader had 374 dp of reading space with Details closed and 218 dp with Details open. At 375 dp, the paused backlog left 147 dp. [Visual rubric](android-first-parity-verification.md) · [Portrait checks](../../../target/android-saved-duration-clock/android-portrait.log) · [Landscape checks](../../../target/android-saved-duration-clock/android-landscape.log) · [Shared EPUB checks](../../../target/android-saved-duration-clock/android-shared.log)

Digital capture of the standard APK measured zero added frames at all four tested sentence joins. ADB listed zero physical devices. [Digital tests](../../../target/android-saved-duration-clock/android-digital.log) · [PCM results](../../../target/android-saved-duration-clock/android-digital-analysis.log) · [ADB output](../../../target/android-saved-duration-clock/physical-adb.log)
