# Presented-frame boundary scheduling

The adaptive word poller now uses the same presented-frame convention as the
highlight lookup. At clock value N, frame N−1 is the last confirmed frame;
a word starting at N is first present at clock N+1. Previously a poll exactly
at a touching word boundary could treat the next word as active for scheduling
while the painter still correctly showed the previous word, postponing the
next observation by up to the ordinary polling interval. The scheduler now
requests its minimum bounded delay in that case and never predicts a future
playback frame.

Eight host tests passed, covering exact touching boundaries, gaps, pause,
speed, rate, overflow and consistency with the actual timeline lookup. The
normal Android APK SHA-256
`3141214844af15f5f9fc9111bf64dd05cc551c1f90d2ee385bfb41c697d8e3f2`
built and passed packaged-asset checks. In a disposable silent Android 15
x86-64 emulator with ARM translation, a local Leokani model and a five-sentence
fixture, [a word was visibly marked](playback-10.png) and [the chapter
completed](playback-20.png). That capture runner failed pulling its screen
recording after collecting screenshots, so it is not a complete passing run
and did not collect a crash buffer.

A separate [normal-build live playback and seek test](../emulator-highlight-boundary-live/test-result.txt)
passed with the same APK, an explicit pass marker, `OK (1 test)`, and an empty
sampled crash buffer. Neither emulator run measures the precise boundary case,
render latency, acoustic word timing, natural transitions or phone performance.
The Moto was not connected.
