# Live chapter statistics and seek

The [test](LiveTimelineTest.java) ran the debug APK (SHA-256 `9e291fcbbf51062e5e267da535fcc3f407e100e2a389dcb13f71f1675cdd4108`) on a disposable silent Android 15 x86-64 emulator with ARM translation at 320 × 640 dp. It used the local Leokani voice and the 24-sentence [synthetic book](../emulator-submitted-prefix/book.json) and [library](../emulator-submitted-prefix/library.json).

The [result](test-result.txt) observed 11 prepared sentences and six fully generated sentences in the playback queue, then used the accessible chapter slider to seek to sentence 12. It waited until the retained-audio check cleared and playback advanced to sentence 13. The crash buffer was empty. A previous [run](initial-test-result.txt) also observed live preparation and queued audio and reached the requested seek position.

This is a silent emulator state/navigation test. It does not independently measure queue occupancy or verify the audio waveform, sentence transitions, word alignment, TalkBack or physical-device behavior.
