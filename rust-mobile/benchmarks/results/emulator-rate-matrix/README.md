# Android playback-rate preset check

The normal APK (`3141214844af15f5f9fc9111bf64dd05cc551c1f90d2ee385bfb41c697d8e3f2`)
ran with local Leokani and eSpeak in a disposable Android 15 x86-64 emulator
using ARM translation and disabled audio output. The [test](RateMatrixTest.java)
paused playback, selected 0.5×, 0.75×, 1.25×, 1.5×, 2× and 1× in turn,
checked that the chapter slider stayed fixed while paused, and resumed and
paused after each selection. The [result](test-result.txt) passed; the sampled
crash buffer was empty. An initial 800 ms observation at 0.5× stayed in the
same sentence ([earlier result](short-half-rate-result.txt)). The extended run
waited eight seconds at 0.5× and observed the slider advance from sentence 2
to 4. The 0.75× observation stayed in the same sentence over 800 ms; all other
brief observations advanced.

This is a control and chapter-position smoke test, not a measurement of actual
playback rate, pitch, acoustic quality, word-boundary accuracy, physical touch,
spoken TalkBack, or Moto behavior. The private emulator and ADB server were
stopped after the run. The test JAR is generated from the Java source using
the Android 36 UI Automator and build tools; [run.py](run.py) uses the local SDK
and voice assets and expects the JAR at `/tmp/narrator-rate-matrix.jar`.
