# Desktop reader accessibility controls

The desktop Play, voice and previous/next sentence controls expose button roles, labels and activation handlers. A local Xvfb run with an isolated, enabled AT-SPI bus exposed all four controls. AT-SPI activation moved the chapter slider 1 → 2 → 1, changed the voice label from Leokani to Phonon and back, and changed the Play label to Pause playback. See [the captured result](result.txt) and [test script](check.py). The desktop suite passed 114 tests.

This is an AT-SPI action smoke test with a synthetic book and null audio. It does not test spoken screen-reader output, keyboard focus traversal, other platforms, audible playback, or full accessibility parity. The script depends on local Xvfb, eSpeak and model paths; it uses an isolated in-memory accessibility setting.
