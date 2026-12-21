# Resume handoff diagnostic

A temporary diagnostic Android build ran on a silent Android 15 x86-64 emulator with ARM translation, using Phonon and the [three-sentence fixture](book.json). The [one-action test](PausedSettingTest.java) failed to reach a durable playing state; see [test output](test-result.txt).

The [filtered events](events.log) show that the Resume request reached replacement job 2 while the global audio interruption was still set. `resumeOutput` returned false and the player stayed paused. The replacement worker called `prepareSession` approximately 1.88 seconds later, clearing the interruption; the original Resume request was not retried. This establishes the ordering in this run, not the cause of every failed attempt or a safe retry policy.

The diagnostic logging was removed after the run. This does not validate acoustic output, word timing, navigation or cancellation races, or a physical device.
