# Deferred Resume and playback progress

When Resume arrives before the replacement audio worker clears the previous interruption, the service now retains the request for that job. It applies the request when that worker is ready; a pause, stop, navigation, or replacement clears it. The player reports the requested state while preparation is pending.

A temporary diagnostic build ran on a silent Android 15 x86-64 emulator with ARM translation, a local Phonon model, and the [three-sentence fixture](book.json). The [test](PausedSettingTest.java) paused playback, changed precise timing, sent one Resume action, and observed the reader advance into sentence 2. The [events](events.log) show the request was deferred for job 2 and applied when that job prepared; [test output](test-result.txt) passed. Android's media session separately reported a playing position beyond 11 seconds. The crash buffer was empty and the emulator was stopped.

A [separate standard-build run](../emulator-deferred-resume-cancel/test-result.txt) sent a subsequent pause and observed it remain paused for eight seconds. Host checks covered deferred-request job replacement, cancellation and single consumption, and existing audio-resume, job and visibility gates. They do not prove every concurrent lifecycle or audio-focus race. The initial progress run was interrupted and did not produce a result; its state was not treated as a pass.

Temporary tracing was removed. The final standard debug APK has SHA-256 `37f2cdccbb5e8f48e851d2e0c4777b06d3ec13473bc411a27ca7002c22cc4f4b` and passed its archive check. The progression test used the diagnostic build; the final APK was not re-run on a physical phone. The emulator was silent, so audible continuity and word timing remain unverified.
