# Desktop volume on close

The reader now fences pending volume saves and writes its latest level during normal reader teardown. A host race test checks an older queued save cannot overwrite that final value. The desktop suite passed 60 tests, with five model/device tests ignored.

A disposable Linux Xvfb run used [this test](close-test.py) to change volume to 40% and immediately send a normal window-close event before the 200 ms debounce expired. It verified that no settings file existed before the close event, that the window disappeared, and that the resulting settings file contained the 40% level and last audible level. The temporary library and display were removed.

The test covers a normal window close on Linux. Forced termination, sudden power loss, other operating systems, and actual audio output are not covered; a failure to write is reported on stderr during teardown.
