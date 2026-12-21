# Deferred Resume cancellation ordering

A temporary diagnostic build ran on a silent Android 15 x86-64 emulator with ARM translation and a local Phonon voice. The [test](PausedSettingTest.java) requested Resume after changing timing, then paused again. In the [trace](events.log), the job 3 request was armed, cancelled by Pause, and subsequently ignored when the worker became ready. The reader remained paused for the test's eight-second observation; [test output](test-result.txt) passed and the crash buffer was empty.

This demonstrates the recorded ordering, not all cancellation, notification, audio-focus, or device lifecycle races. It does not validate audible playback or word timing. Temporary trace logging was removed after the run.
