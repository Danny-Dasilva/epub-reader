# Desktop estimated finish

The desktop progress area now shows an estimated local finish time while
playing. It uses the existing remaining-sentences and observed-pace estimate,
and calculates the local time off the UI thread. The date is included if the
estimate falls on another day. Pausing hides it; session, sentence and estimate
checks fence asynchronous results after a seek or playback replacement. The
chapter slider's accessible name also includes the estimate.

In a disposable Xvfb session with Leokani and muted real-time PipeWire output,
[the test](check.py) observed the estimate while playing, its removal on pause,
and its return after resuming; see [output](test-result.txt) and the
[capture](playing.png). An earlier real-time run showed the text visually but
not as a separate accessibility node, so it was also added to the slider's
name. A subsequent test used the wrong resume label before the final passing
run. These checks do not establish accurate finish predictions, audible
quality, spoken screen-reader behavior, seek races or other platforms.

The offline desktop suite passed 212 tests with 12 ignored and the debug build
passed. The tested binary SHA-256 is
`1eb20bc5d7edc2de5e1182fc3a0c287357c4553095fd726b86659cc56d6d07cb`.
