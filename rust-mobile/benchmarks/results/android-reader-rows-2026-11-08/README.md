# Reader row planner: isolated emulator smoke

These checks used an isolated Android 15 x86_64 Google APIs emulator with ARM64
translation, KVM, host graphics and audio output disabled. They do not measure
physical-device performance, audible sound, word-boundary accuracy, or animation
smoothness.

The installed debug-signed benchmark APK was `app-benchmark-reader-rows.apk`,
SHA-256 `cabb236bab617ce3de23a50aaef2d714c08f1d8c3d3d33ca77d24606961c5217`.
Models were copied into the app's private files directory; the unsigned aligner
SHA-256 was `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.

[Leokani](leokani.json) imported the sample EPUB and generated 60,000 PCM
samples. [Phonon](phonon.json) imported the alphabetic fixture, generated
51,840 PCM samples, and returned four structurally valid source/sample word
ranges. A [mixed-direction fixture run](phonon-mixed.json), SHA-256
`952dfe5118ece8d4980eacf7268f79e2bfe7fadeddcdbde8d87e30835c7cf3db`,
generated 30,720 PCM samples for its heading and one structurally valid range.

The [mixed reader screenshot](mixed-reader.png) visibly shows one `Coast`
heading and the English/Arabic paragraph, rather than the duplicate synthetic
and real heading in the earlier screenshot. It does not validate Arabic speech
or acoustic timing. Two bounded screenshot passes, one immediately after the
benchmark and another after selecting a previous sentence and pressing Play,
captured **zero active-highlight candidates** with the fixed color threshold;
their [first](frames/capture.json) and [second](frames-playback/capture.json)
records are retained. The [final screen](highlight-retry-finished.png) shows
the reader after playback with an unsupported-spoken-text warning. These
negative captures do not prove a highlight failure: the runs were not
frame-synchronized, and playback may have ended or selected unsupported text.
They also do not establish highlight motion or timing accuracy.

For a third bounded pass, the chapter was reset to the beginning and Next was
pressed twice to select the English sentence before capture started and Play was
pressed. Four candidate frames were retained. The [captured frame](frames-from-start/frame-070.png)
shows the actual Phonon-selected word `lighthouse` highlighted alongside Arabic
text and one visible `Coast` heading. The earlier misses are consistent with
playback having finished or a different/unsupported selection; their exact
cause was not established. The sparse screenshots do not establish crossfade
smoothness, Arabic speech alignment or acoustic timing accuracy.
