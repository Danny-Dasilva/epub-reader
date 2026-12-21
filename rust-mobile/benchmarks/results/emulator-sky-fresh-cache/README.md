# Sky playback cache with a missing timing model

On a disposable Android 15 emulator (720 × 1604, 280 dpi, audio disabled),
the synthetic `../emulator-sky-live/fixture.epub` used the bundled Sky voice
without the timing model. Before seeking, the last sentence was shown as
waiting while an earlier sentence was preparing (`before.png`). A seek to the
last sentence started playback (`starting.png`). After that sentence finished,
the reader was moved back to the previous sentence: the last track segment was
shown in the retained-audio color (`retained.png`). The warning and action to
download word timing remained visible (`replay.png`).

The track pixel changed from waiting RGB (167, 82, 24) to retained RGB
(217, 102, 29), matching the current dark palette. This is an observed
retained state, not an instrumented cache-hit test or a latency measurement.
The emulator used the synthetic short book and did not test sound, alignment,
model installation races, a corrupt installed timing model or a phone.
The emulator exited with code 134 when interrupted for cleanup after the
screenshots had been captured.

Two Sky cache-policy host tests passed. The default Android release library,
Sky-only release check, diagnostic cache-feature debug check and debug APK
assembly passed; the APK asset verifier passed. APK SHA-256:
`08b7c23d594d2b2fc8211a2e59e1d4de130035f875cda9b45165c9f9ddbfd7b9`.
