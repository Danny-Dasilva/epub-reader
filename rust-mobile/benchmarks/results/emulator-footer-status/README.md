# Concise chapter preparation status

The Android timeline keeps the live queued and submitted-ahead counts in its
pinned queue line. The separate preparation line appears only for pending work
or a condition such as a failed preparation, full temporary cache, or a wait
for word timing. This removes the duplicate queue count and `To prepare: 0`
when no work is waiting; the detailed statistics remain available.

Sixty host timeline and scheduler tests passed, including cases for empty work,
in-progress preparation, unavailable items, cache-full guidance and waiting for
alignment. The normal APK SHA-256
`031b1264ad53f78135de7ce4628be0228a90a7e7730f607349676c13d0a30663`
ran on a disposable Android 15 x86-64 emulator with ARM translation, a local
Leokani model, and a 24-sentence synthetic book. When stopped, the test observed
24/24 prepared and 24 retained without an empty preparation line. During
playback it observed the pinned queue count and expanded queue details, then
sought and observed subsequent playback progress. The test reported its
explicit pass marker and `OK (1 test)`; the sampled crash buffer was empty.

The emulator had silent output. This does not verify audible transitions,
word-boundary accuracy, device performance or all cache-failure combinations.
The Moto was not connected. The saved runner expects a compiled test jar at
`/tmp/narrator-footer-status/test.jar` including the legacy
`android.test.RepetitiveTest` shim from the timeline-a11y test.
