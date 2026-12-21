# Compact timeline accessibility

A disposable silent Android 15 emulator at 320×640 dp ran the standard APK `ac3fd9760fd068b087df05d49765690c67391c6c42f623f0d134e28fdceb7af3`, with a synthetic three-sentence book and no voice installed. An active Android UI Automator session found the collapsed statistics toggle with chapter progress in its label, expanded it, advanced the chapter seek bar by one sentence, and collapsed the panel. The [test output](test-result.txt) and [source](TimelineDetailsTest.java) record the actions; the crash buffer was empty.

A preceding one-shot `uiautomator dump` returned only the host view. This active-session test confirms the controls were available to that test session, but does not explain the one-shot result or establish TalkBack speech, traversal, live playback, timing or physical-device behavior.
