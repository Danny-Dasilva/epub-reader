# Search-result freshness check

On the Android 15/API 35 emulator, the baseline returned ten matches for
`test` and still displayed those matches after editing the query to `testq`
(`baseline-results.png`, `baseline-edited.png`). Selecting those stale rows
could navigate to a result for a different query.

The candidate clears results and their matching count when the input changes,
and invalidates pending search completions with a revision. Editing `test` to
`testq` then back to `test` left results empty until Find was pressed again;
selecting the fresh result navigated to chapter 1 (`candidate-edited.png`,
`candidate-away-back.png`, `candidate-navigation.png`). The existing epoch
primitive's focused test checks that an old search cannot complete after an
edit away and back, even if the query text matches again. This test exercises
the epoch logic; the emulator run did not force a delayed search race.

Six epoch tests, the normal optimized Android build, and debug APK packaging
passed. This was one manual test book on one emulator; accessibility, alternate
IMEs, timing stress and physical devices were not checked. Original installed
APK and staged JNI were restored; the test library and progress JSON were
restored byte-for-byte and verified by SHA-256.
