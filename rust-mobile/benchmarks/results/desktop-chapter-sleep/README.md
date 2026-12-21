# Desktop chapter sleep interaction

An isolated Xvfb and AT-SPI run used a synthetic two-chapter book, Leokani, and muted host PipeWire output. The test selected chapter sleep while stopped, observed the first chapter pause, resumed into the second, then armed the timer again, navigated to the second chapter and observed a pause at the final boundary. It also armed and cancelled chapter sleep during playback and verified that playback continued into the next chapter. The temporary library was removed after the run. See [check.py](check.py).

The accessibility bus emitted signature warnings and the desktop portal reported a secret-proxy warning on shutdown; the assertions passed. This smoke test does not verify audible boundaries, all timer-edit and seek races, keyboard navigation, or physical output devices. An ALSA null backend cannot apply pause on this host.
