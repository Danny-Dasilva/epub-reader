# Deferred Resume across Home and return

A temporary diagnostic build ran on a silent Android 15 x86-64 emulator with ARM translation, a local Phonon voice, and background playback disabled. The [test](PausedSettingTest.java) sent Resume while a replacement job was preparing, pressed Home, confirmed Android reported the media session paused, then reopened the reader and observed the playing control. The [trace](events.log) confirms the pending job 2 Resume was cancelled before the worker became ready; [test output](test-result.txt) passed. The crash buffer was empty.

The resumed control state was observed for three seconds; the test did not measure audio frames after returning or validate audible output. Background-enabled playback, focus loss, rotation, process death, and physical-device behavior remain unverified. Temporary trace logging was removed after the run.
