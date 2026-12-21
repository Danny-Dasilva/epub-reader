# Sky title and number highlighting in Android

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
320 × 640 viewport and silent output ran the default-feature APK SHA-256
`6a0165bf0b726faa7e5ba201837ef106cb34b433b2c252ba167a83da2138cb71`.
The app used Sky, precise word timing, local eSpeak data and the unsigned CTC
model used in prior Android validation. The model and vocabulary hashes are
in [model-sha256.txt](model-sha256.txt). The synthetic [book](book.json) was
staged as parsed JSON, so this does not test EPUB import or sentence splitting.

Both sentences were prepared and retained; the second timeline segment showed
the aligned color ([capture](retry4.png)). During silent playback the reading
view painted an emerald mark on [“Dr.”](mark-1.png) and later on
[“12”](mark-2.png); the [recording](playback.mp4) also shows subsequent words
and playback completion. The app process remained present and the emulator's
crash buffer was empty when sampled. These visual samples show the source
ranges reached the UI, not whether their timing matches audible speech.

The initial attempt staged the signed host CTC fixture and failed with an
unsupported `ConvInteger` operator. After stopping the test app, the model was
replaced inside the disposable emulator with the known unsigned Android model,
its hash was verified and the app was restarted. The earlier host corpus used
the signed model, so its exact boundary values are not Android measurements.
The emulator and its private ADB server were shut down afterward.

This is a single silent synthetic run, not an acoustic or perceptual timing
evaluation, a physical-device performance test, an installer test, or proof of
full highlighting and reader parity. The final-chapter footer's “reached the
end” text is a reading-content footer also present in the web reader; the
separate playback status switched to finished after playback ended.
