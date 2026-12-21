# Desktop pause and generation-speed smoke check

An isolated fixture was played muted through the host PipeWire output using the desktop app and local Leokani model. The capture changed TTS generation speed during playback, paused, changed the speed again, and resumed. `paused-after.png` shows “Paused” with TTS at 1.25×; `resumed.png` shows the following sentence and the pause control. The isolated preference file held 125%. At 1024×768, the adjusted volume slider also kept the transport row on one line while muted.

The run is a visual smoke check. It does not independently verify pause timing, exact sample preservation, word-boundary accuracy, audible transitions or other devices. The earlier ALSA null output rejected native pause; no fallback for that backend is introduced here. The capture script uses local paths and a real PipeWire server, so it is not a portable automated test.
