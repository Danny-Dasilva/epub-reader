# Timing model installed during playback: retry

A disposable Android 35 x86-64 emulator with ARM translation and audio
disabled ran the default-feature candidate (APK SHA-256 `9cd6ee71260b2d0f621056b6bef0a07ee0f172dc3d5e536b1962e62aa44fb5fb`). The
synthetic `../emulator-chapter-fence-races/fixture.epub`, Sky and eSpeak were
staged; the timing model was absent. No screen recording was used.

During playback the reader showed the missing-model action. After downloading
the model, [the corrected message and restart action](ready.png) appeared.
Tapping restart returned the reader to [Playing](restart.png), with the
completion notice no longer requiring a restart. Later captures show
[sentence 2](later2.png) and [sentence 3](live2.png). ADB temporarily went
offline and reconnected to the same running emulator. The captured Android
event buffer contained no crash or ANR entries. The emulator log includes a
bad color-buffer handle and SwiftShader warnings; their effect is unknown.

No word mark was captured, and playback spent a long time preparing between
sentences in this software emulator. These observations do not establish
word-timing accuracy, audible continuity, physical-device performance, or
that every restart race works. The earlier interrupted run is documented in
`../emulator-active-timing-restart/README.md`.
