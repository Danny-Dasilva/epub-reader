# Desktop imported Sky voice

The desktop library now offers an explicit action to apply a matching Sky v3
voice from saved web-backup preferences. It uses the same voice-selection and
persistence path as the reader. The action states that model files are
required; it does not download them. Unknown voice IDs are not mapped.

The offline desktop suite passed 212 tests with 12 ignored, including a backup
file import with Sky v3 and duplicate-progress preservation. A disposable
Xvfb and AT-SPI [check](check.py) staged a synthetic imported library, applied
the voice action, observed the saved `sky` preference and opened the reader
with Sky selected. See [output](test-result.txt) and [capture](reader.png).
The test supplied no Sky model and did not exercise the real file picker,
playback, spoken accessibility, restart after closing, or other platforms.
The tested Linux debug executable SHA-256 is
`aeb2c60f062fb6606b19bad443990256f0ea98c7cfe9fb87958b588daea599f2`.
