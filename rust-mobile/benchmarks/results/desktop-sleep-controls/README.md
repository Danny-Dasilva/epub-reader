# Desktop timed sleep control smoke test

On an isolated Linux Xvfb display and AT-SPI bus, `check.py` opened a synthetic book, selected the five-minute timer, confirmed it remained at 5:00 while stopped, started playback and observed 4:57, then paused and confirmed 4:56 remained unchanged for two seconds. It cancelled the timer through its accessible action. The test used a null audio output and an isolated temporary library, which it removed afterwards.

The bus emitted AT-SPI signature warnings and the desktop portal reported a secret-proxy warning during shutdown; the assertions passed. This checks control actions and the visible countdown, not audible output, full-duration expiry, real-device pause behavior, keyboard navigation, or the missing chapter-end option.
