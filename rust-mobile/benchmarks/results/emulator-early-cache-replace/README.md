# Experimental cached-start replacement session

An isolated Android 35 x86_64 emulator ran the ARM diagnostic build with the same Sky fixture as the [early-start run](../emulator-early-cache-start/README.md). The test pressed Play during sentence 1 synthesis, left the reader after the first output, reopened the book and requested playback again. The [trace](events.log) shows job 1 starting output, its in-flight synthesis ending incomplete, and job 2 subsequently acquiring the voice and submitting audio. The crash buffer was empty.

The replacement request at 56.302 s did not submit its first output until 96.173 s. Its first sentence lookup missed and was regenerated; the reason for that miss was not established by this trace. This single translated-emulator run exposes an unresolved replacement-startup cost and does not establish audible quality, seamless transitions, or physical-device behavior.
