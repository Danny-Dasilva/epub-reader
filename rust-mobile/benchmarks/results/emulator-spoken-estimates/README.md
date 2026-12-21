# Spoken-sentence estimates

Chapter/book remaining-time estimates and the chapter clock count the sentences that `SpeechCursor` will narrate: duplicate synthetic titles and later non-linear chapters are excluded, while an explicitly selected non-linear chapter is included. Reading progress continues to use stored sentence positions. The estimate is based on an average sentence duration, not measured future audio.

Five `speech_cursor` host tests passed, including comparing counts with actual cursor traversal for duplicate headings, supplementary chapters, middle starts, chapter ends, and out-of-range positions. Android release check and build with `experimental-sky` passed.

On a silent software Android 35 emulator, a synthetic book with a duplicate title in each chapter showed [15 seconds for chapter one and 25 seconds for the book](first.png), versus 20 and 35 before this change. The [detail clock](details.png) showed approximately 0:00 / 0:15. Moving to [chapter two](second.png) showed 10 seconds for both chapter and book and a 0:00 / 0:10 clock. Its synthetic EPUB was staged directly into the empty emulator app library. No voice model was staged, so these observations do not validate playback, accurate audio timing, finish-time projections or the real device. Android System UI temporarily displayed a not-responding dialog during first boot and recovered.

APK SHA-256 `1962af124e12131f21cc1cd0d2fc5e2fae0f2465f4aabafa450e02cd10d44e04` passed ZIP and signature checks and was installed on the dozing Moto without clearing data or launching the app. Physical interaction and full parity remain unverified.
