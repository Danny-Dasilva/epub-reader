# Android grapheme highlight attempt

The current default-feature Android release native library was built with the shared Cargo target and packaged in the debug APK. APK SHA-256: `683b6632b1620eeab9550d3a48f9ae90834204d81eb211dfa402ad025f759726`. Staged assets, ZIP integrity and v2 signature verification passed. The APK was installed on a new disposable Android 15 x86-64 emulator using ARM translation and software graphics. A synthetic book containing `The café door opened.` and local Leokani/eSpeak files were staged in its app data.

The app reached the library and opened the book; `reader-ready.png` shows the sentence and preparation state. The emulator repeatedly reported System UI and system-process timeouts. After Play, `retry.png` showed “Android playback service did not start”; the Android input service then became unavailable and the system died. The attempted screen recording did not produce usable highlight evidence. `error-log.txt` and `crash-log.txt` retain the observed failures, including unrelated emulator system-process crashes. This run does not establish the cause of the service failure or validate timing, audible playback, word marks, continuity or physical-device performance.

The disposable emulator was stopped and its temporary AVD removed. No Moto was listed by ADB. The APK remains in `apps/android/gradle/app/build/outputs/apk/debug/` for later testing.
