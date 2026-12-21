# Desktop playback statistics validation

The GPUI desktop reader was run with the 120-sentence synthetic search fixture,
Leokani, Xvfb at 1024×768 and an ALSA null output. `before.png` shows the initial
rough estimate; `playing.png` shows book position, chapter time and remaining
time after generated sentence durations became available. The screenshots are
visual evidence, not an automated assertion or a listening test. A null output
cannot establish acoustic quality or real-device audio timing.

The desktop test suite passed 88 tests, with 5 ignored, using the existing shared
Cargo target and offline dependencies. The saved `stats-test.py` records the
local setup used for the screenshots; its absolute paths and temporary model and
runtime dependencies must be adjusted on another machine.
