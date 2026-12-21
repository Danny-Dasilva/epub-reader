# Current Android multiword highlight capture

A disposable Android 15 x86-64 emulator with ARM translation and silent output ran debug APK SHA-256 `d50480c82c13bf875c5b70bf66c90eba2b184d6d49e72c225c01e920dfd78903`. The local Leokani voice and eSpeak data were staged, and a [synthetic book](book.json) containing 16 repetitions of “The ocean rolls gently.” was opened at 320 × 640 pixels. The app's precise word timing preference was enabled by default.

After Play, 48 screenshots were captured with a 0.55-second delay between capture requests; capture overhead means they are not a precise frame clock. In [frame 12](frame-12.png), the current sentence has a purple mark on “ocean”; in [frame 13](frame-13.png), it is on “gently”. Both show the same sentence selected and live queue counts. At the end, the media session reported PLAYING at approximately 29 seconds; the crash buffer was empty.

This demonstrates different words being marked during one silent emulator playback, not acoustic alignment accuracy or smooth animation between captures. The repeated synthetic phrase, translated emulator and disabled audio output do not establish natural sentence transitions, timing against speech, spoken TalkBack, performance or behavior on the Moto. The emulator and private ADB server were removed after the test.
