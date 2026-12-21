# Search result accessibility and navigation

Android search results now expose labeled buttons with chapter, page and excerpt, and the results viewport exposes accessibility scroll actions. Search page and query changes reset its scroll position. A result callback also checks that the search is still open and complete, the query still matches, and the result is still present before navigating.

A disposable silent Android 15 x86_64 emulator with ARM translation ran the standard APK `a85186983900b4518096ce31da04f4305768303483b2852a660126b0f73d38c4` at 320×640 dp, using a 120-sentence synthetic book without a voice model. The [UI Automator test](SearchResultsTest.java) found the results scrollable, observed result 4 move after a scroll, moved to page 2 and confirmed its first result returned to the original top position, returned to page 1, and activated result 4. The chapter slider then showed sentence 4. See the [test output](test-result.txt); the crash buffer was empty. Nine reader-search tests passed, and the APK passed staged asset, archive and signature checks.

This does not prove every stale-action race, spoken TalkBack traversal, audio playback, long-book performance or physical-device interaction. The emulator and its private ADB server were stopped.
