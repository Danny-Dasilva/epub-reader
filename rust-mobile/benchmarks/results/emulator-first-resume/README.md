# One-tap Resume investigation

A silent Android 15 x86-64 emulator with ARM translation exercised a paused Phonon session, changed precise word timing, and sent one Resume accessibility action. The [test](PausedSettingTest.java) checked for the playing control again after three seconds; the [final attempt](test-result.txt) failed. The [failure capture](failure.png) shows the control back in the paused state while the replacement was preparing speech.

An [intermediate attempt](transient-playing-attempt.txt) reported a pass by observing the playing control once, but its [later screenshot](transient-playing-after.png) showed the app had returned to paused. That result was a false positive. Earlier failed attempts are retained in `first-attempt.txt` and `second-attempt.txt`.

Job fencing, waiting for the replacement worker, and suppressing stale playback samples did not establish a durable one-tap resume in these runs. Those experimental changes were removed. The underlying cause remains unproven; the earlier paused-settings build may require another Resume attempt while the replacement starts. This is not an audio or physical-device test.
