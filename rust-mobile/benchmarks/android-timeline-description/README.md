# Android timeline description test

The seek UI Automator test checks the chapter slider's accessibility name, range and supplementary progress description, then seeks to another sentence and checks that the value and description update. A second test starts playback with a staged voice and checks that a nonzero live queue and sent-ahead count appear in the slider description. On Android 11 or newer the tests read `stateDescription`; on older devices they check the content-description fallback.

Build the test with SDK platform 36 and build-tools 36.0.0:

```sh
ANDROID_HOME=/path/to/android-sdk bash rust-mobile/benchmarks/android-timeline-description/build.sh /tmp/narrator-timeline-description.jar
```

Run only with a disposable fixture book already open in the current app. The seek starts playback and changes the selected sentence, so do not use a personal book for this check. For an explicitly selected ADB device:

```sh
adb -s DEVICE_SERIAL push /tmp/narrator-timeline-description.jar /data/local/tmp/narrator-timeline-description.jar
adb -s DEVICE_SERIAL shell uiautomator runtest narrator-timeline-description.jar -c 'test.TimelineDescriptionTest#testDescriptionTracksSeek'
```

For the live queue test, stage a voice and open a disposable multi-sentence chapter, then select `test.TimelineDescriptionTest#testDescriptionIncludesLiveQueue` instead. Both tests passed separately on disposable Android 15 emulators with earlier APKs; see the [seek output](../results/emulator-timeline-description-current/test.txt) and [live output](../results/emulator-timeline-description-live/test-result.txt). These checks establish node fields and action behavior only—not spoken TalkBack output, actual audio or physical-device timing. The test uses the existing legacy runner annotation shim from `../results/emulator-timeline-a11y/`.

`testDescriptionIncludesPendingWork` starts a disposable chapter and checks that a nonzero count still to prepare is included with the handoff and sent-ahead counts. Use a chapter large enough that preparation will still be in progress when playback starts.

`testStoppedPreparationDescription` checks the stopped chapter's remaining work. Immediately after the live pending-work test, `testPausedPlaybackKeepsQueueDescription` pauses playback and checks that queue counts remain available. The [large-text emulator results](../results/emulator-stopped-large-queue/README.md) exercise this sequence.

For `testWholeChapterPreparationAtSavedPosition`, stage Leokani and open `e2e/fixtures/sample.epub` stopped at its saved first prose sentence. The test checks that all 13 sentences prepare while the slider holds at sentence 3 and the ready-from-here count remains 11. [Saved-position results](../results/parity-ux-audit-2026-11-17/android-resumed-preparation-verification.txt)

Use the same saved position with the `diagnostic-preload-retry-once` build for `testRetryPreparationBeforeSavedPosition`. It injects a one-time failure in sentence 2. The test uses the accessible Retry action and checks that coverage returns from 12/13 to 13/13 with the playhead and the 11 ready sentences preserved.

With a long chapter and a local voice at 320 or 375 dp, `testPausedBacklogViewport` measures the reading viewport with Details open and pauses while both pending preparation and submitted audio are present. It checks that the summary, queue and TTS counts fit in three lines at 175% system text. `testPausedBacklogStatisticsOverview` checks the full bounds of the first four metrics, then scrolls to the preparation details and checks that audio remains paused at the same sentence.

Open the first chapter of [the typography fixture](../results/web-block-hierarchy/fixture.epub) on Android 9 or newer for `testVisibleEpubHeadings`. It checks the native headings for the chapter, section and nested section.

For `testColdChapterPace`, open a disposable chapter with no installed voice at 320 dp and 175% text. It verifies that the estimated pace is reachable in expanded Details at 1× and 2× and that the speed change leaves the playhead in place.

`testFinishBook` and `testFinishNarration` play a locally voiced fixture with two linear chapters. The narration fixture also has a trailing supplementary chapter. The checks wait for the appropriate completion label on the accessible track. After normal completion has saved its position, force-stop and reopen the same book for `testRestoreBookCompletion` or `testRestoreNarrationCompletion`.

`testStoppedCacheFullDescription` requires a diagnostic small-cache build and a disposable long chapter; it checks the waiting count and cache-full guidance. See the [cache-full emulator results](../results/emulator-cache-full-visibility/README.md).

On a compact screen with enlarged system text, `testExpandedLargeTextDetails` checks the expanded statistics viewport and its accessibility scroll action. `testCollapseLargeTextDetails` closes it. `testExpandedStatisticsViewport` and `testExpandedStatisticsDuringPlayback` report the reading height with Details open. At 320 × 640 with the fully prepared 24-sentence fixture, `testCompactStatisticsOverview` checks the first four metrics and scrolls to the key while verifying the pinned track. [Large-text details results](../results/emulator-large-status-details/README.md) · [Compact statistics results](../results/parity-ux-audit-2026-11-17/android-statistics-verification.txt)

With the standard APK, a compact screen and the stopped 24-sentence fixture, `testCompactPreparedViewport` waits for all 24 sentences to be ready before reporting the reading viewport and footer bounds. `testCompactSentenceNavigation` opens Details, taps both sentence controls and confirms that collapsing Details restores the compact layout. `testCompactResumeFollowWhilePaused` starts and pauses narration, swipes the book text, and checks that Resume follow works with Details collapsed while the audio position stays paused.

At 320 dp, `testCompactTransportBounds` checks that all seven player buttons fit on one row with targets at least 44 × 48 dp. `testCompactPlayingViewport` reports the available reading height and confirms that the chapter queue is still present during playback. `testCompactPauseNotice` checks the explicit paused state and Resume action. On the two-chapter fixture, `testCompactChapterAndSettings` also exercises both chapter buttons, Settings, and a playback speed change.

For a synthetic held drag, `testHeldDragReportsPreviewValue` checks that the numeric value matches the preview description after moving into the second half of the chapter. Its [emulator runner and result](../results/emulator-slider-drag-value/README.md) use a disposable 24-sentence fixture and injected touch events.

`test.RapidScrubTest` starts with a stopped, fully prepared copy of the disposable [24-sentence fixture](../results/emulator-submitted-prefix/book.json). On Android 11 or newer it checks the exact preview target and remaining-time readout for twelve rapid moves in both directions and two paced moves. It also checks that cancellation preserves the position and that releasing starts playback from the selected part of the chapter. [Before and after evidence](../results/parity-ux-audit-2026-11-17/android-scrub-verification.txt)

For `test.RapidScrubTest#testDirectTapWithHiddenChapterTitle`, open the first chapter of the [typography fixture](../results/web-block-hierarchy/fixture.epub) with local Leokani, starting stopped at sentence 1. On Android 11 or newer, four single taps select visible sentences 2, 4, 2 and 5 across stopped and paused playback. The test checks the committed slider value, queue readout, TTS coverage, and track bounds after each tap.

`test.VoiceLoadTest#testStoppedInitialization` opens the same fixture from the library with local Leokani installed and a cold app process. It checks the Play description during real initialization and scrolls the library if needed on a short landscape viewport. `test.VoiceLoadTest#testPlaybackInitialization` starts cold Sky playback. For the second test, open the fixture without a voice, let stopped preparation report the missing voice, then stage local Sky and eSpeak in the disposable app before clicking Play. Use 160 dpi and 175% system text at 320 × 640, or 640 × 210 for the stopped landscape case. The tests check the meter range and placement, a visible transport target, and the transition out of initialization. [Verification](../results/parity-ux-audit-2026-11-17/android-transport-loading-parity-verification.txt)

`test.ContinueReadingTest` uses the five-sentence Narration sample with local Leokani, the third sentence saved, and 175% system text. Start in the library at 640 × 210 for `testOpenQuietlyAtSavedSentence` and `testResumeFromSavedSentence`. The first test leaves the reader open for `testPlayAfterOpen`. Restore the same saved position before testing Resume. `testPortraitActionsFit` checks the card at 320 × 640. [Fixture](../results/emulator-leokani-audio-current/book.json)
