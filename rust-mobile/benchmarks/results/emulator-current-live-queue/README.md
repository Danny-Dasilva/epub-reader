# Current Android live chapter queue

A disposable Android 15 x86-64 emulator with ARM translation and silent output ran debug APK SHA-256 `d50480c82c13bf875c5b70bf66c90eba2b184d6d49e72c225c01e920dfd78903`. The test staged the local Leokani voice and eSpeak data and opened the 24-sentence [synthetic book](../emulator-submitted-prefix/book.json).

The [UI Automator test](LiveTimelineTest.java) observed 23 prepared sentences and 11 fully generated sentences queued or entering the queue, used the accessible chapter slider to seek to sentence 12, then observed playback at sentence 14. The [test output](test-result.txt) contains the reported counts; the [capture](after-test.png) shows the state after the test. The crash buffer was empty.

This checks the app's displayed state and navigation on a silent emulator; it does not independently measure the audio queue, listen to sentence transitions, verify word-boundary accuracy or spoken TalkBack, or establish performance on the Moto. The short fixture has single-word sentences, so its colored text does not distinguish word-level timing from sentence highlighting. The emulator and private ADB server were removed after the test.
