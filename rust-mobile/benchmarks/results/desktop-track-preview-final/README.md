# Desktop chapter-track preview

Moving the pointer across the desktop chapter track now previews the target sentence and the state painted at that location: passed, current, audio ahead, preparing, or not prepared. The preview disappears when the pointer leaves. Clicking still seeks and starts playback; a direct virtual-list jump now brings distant selected sentences into view.

The offline desktop suite passed 70 tests, with five model/device tests ignored. The state lookup has a unit test covering each painted state and out-of-range indices. On an isolated Linux Xvfb display, [this scripted run](track-test.py) used a synthetic 120-sentence chapter. It captured a [preview of sentence 91](hover.png), the [cleared preview after exit](exit.png), and the [reader after seeking](seek.png), with sentence 91 visible and selected. The app used an ALSA null device; the temporary display and library were removed.

An earlier run moved the track to sentence 91 while leaving the viewport near sentence 12; the direct list jump corrected that observed case. These checks do not verify audible output, a physical display, accessibility-client interaction, all track states during real playback, or complete app parity.
