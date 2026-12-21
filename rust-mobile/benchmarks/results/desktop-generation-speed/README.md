# Desktop speech generation speed

The desktop Leokani control cycles 90, 100, 105, 110, 125 and 150 percent and persists the selected setting. It restarts an active sentence at the chosen generation speed, with fresh model word timings. This is distinct from changing playback rate; Phonon does not use the setting.

The desktop test suite passed 114 tests. A separate ignored real-model test generated Leokani speech at 90% and 150% through the native output pipeline, checked that mapped word intervals stayed within their audio segments, and observed shorter audio at 150%. These structural checks do not establish acoustic alignment or quality.

An Xvfb capture using the ALSA null output showed a change from 105% to 110% during playback and a persisted 125% setting. `playing-after.png` shows playback and queued-audio state after the live change. The attempt to pause subsequently failed because the null ALSA device rejected the pause command (`snd_pcm_pause`, error 77); `paused-after.png` records that failure rather than a successful paused change. Paused changes, actual audible output, narrow windows, other desktops and device routes require further testing. `capture.py` depends on the local models and tool paths in the script.

A later muted PipeWire smoke check exercised pause, a speed change, and resume; see [the follow-up](../desktop-pipewire-pause/README.md).
