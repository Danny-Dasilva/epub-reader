# Live preparation accessibility summary

The standard debug APK (SHA-256 `7508931ac25a2335f5a98126350397ce8499f1ae9f013f4de65e2a2415fbfc74`) ran on a disposable, silent Android 15 x86-64 emulator with ARM translation and the local Phonon voice. A synthetic three-sentence book was opened, and [the UI Automator test](PreparationTest.java) started playback and inspected the chapter statistics accessibility description. It observed `Preparing sentence 1 · speech` together with queued and retained counts; see [test output](test-result.txt). The crash buffer was empty and the emulator was stopped.

This verifies a live speech-preparation node on an emulator, not spoken TalkBack output, the word-timing phase, audio quality, latency, a real phone, or overall UI parity.
