# Numeric-colon playback: disposable Android emulator

A new, empty API 35 x86-64 AVD with ARM64 translation, host software graphics,
and disabled audio ran the normal-feature APK SHA-256
`2776323af8a26592e63fd553b00974cce87216ef9d5577ebfd328aa154853e1d`.
The installed APK was pulled and matched that hash; its bundled assets passed
`verify-android-apk.sh`. The AVD used its own ADB server, display and data.
No previous AVD, backup or physical device was accessed.

The [synthetic EPUB](fixture.epub), SHA-256
`8bf962efb6f3be77f471b2212f2a392cc3e2460e5e7ff4a64e8325c292a9bcd0`,
contains “The ratio is 2:1.”, “Meet at 10:30 today.” and “The lighthouse shines
brightly.” The reader selected the ratio sentence and later the time sentence
while stopped; saved progress recorded indices 2 and 3 respectively. The initial time-sentence check used Auto with only Leokani staged. Leokani
was then explicitly selected ([voice](voice.png)) and the ratio sequence was
repeated. During these sampled playback sequences the reader showed
“Some words in this sentence cannot be highlighted” ([ratio sequence](ratio-warning.png),
[time sequence](time-warning.png)), and a later ordinary-word highlight was
visible ([image](following-highlight.png)). Progress saves lag playback, so
these screenshots do not prove exact timing of the warning for each individual
sentence or establish that every unsupported word is never highlighted.

All staged Leokani and eSpeak data files matched the host
[hash manifest](model-manifest.sha256) immediately before and after playback;
the EPUB hash also matched afterward. The aligned Leokani model was
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`.
A 1.5 GiB temporary quota reservation succeeded before installation. This is
one silent, translated-emulator smoke, not an acoustic or physical-device test:
it does not establish what the model actually pronounced, sentence-transition
quality, word boundaries, latency, or performance. The pinned-host eSpeak
comparison is reported separately in [numeric-colon evidence](../espeak-numeric-colon-2026-11-09/README.md).

After verification the synthetic app was force-stopped, the disposable emulator,
dedicated ADB server and virtual display were stopped, and only its unique AVD
was removed. Host and guest model manifests remained byte-identical. Other AVDs,
recovery backups and physical devices were not touched.
