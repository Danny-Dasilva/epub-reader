# Live timeline across pause and resume

The normal Android APK `6cc17d27b25257635d0c6818d9008d164d1b6610569044471ec6aa379df1084b`
ran the 24-sentence Leokani fixture on a silent Android 15 x86-64 emulator
with ARM translation. The UI Automator test waited for the queue summary,
paused playback, observed the accessible chapter position remain at sentence
1 across 3.5 seconds, resumed, and observed it advance to sentence 2. Queue
information remained available, and the sampled crash buffer was empty.
See [output](test-result.txt) and [test source](PauseTimelineTest.java).

The [first attempt](first-attempt.txt) failed because the test looked for an
exact label even though the label contains live statistics; the corrected
test uses a matching selector. This is a sampled UI regression, not an
independent audit of queue occupancy, audible playback, timing accuracy,
TalkBack speech, touch input, or Moto behavior. The Moto was not connected.

Build the test with `ANDROID_HOME=/path/to/sdk bash build.sh /tmp/test.jar`;
`run.py` stages the local model and fixture into a disposable emulator and
uses the test JAR path specified in the script.
