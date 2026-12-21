# Current web and Rust reader: exploratory Android emulator checks

On 2026-11-08, an Android 15 x86-64 emulator used ARM64 translation for the
native reader and WebView 124 for a separately installed isolated web probe.
Audio output was disabled. The web measurement ran first, then two native
sample-EPUB trials, then one Leokani and one Phonon matched-text trial. Caches
and emulator/app state were not cleared; host load and thermal state were not
controlled. These are not physical-phone, audible-output, quality, battery, or
statistically reliable speed comparisons.

The served web app was the prior isolated production snapshot described in
[the fresh-build report](../matched-fresh-build-2026-11-08/README.md): its
`src` matched the workspace by `diff -qr` and the recorded root configuration
hashes passed before this run. Its `.next/BUILD_ID` SHA-256 remained
`a21e39854a3d133451933052976c50bc2eae83beae4cab9459c54c74748a3081`.
This does not independently verify all dependencies, public assets, or the
compiled build throughout this run. The probe was updated to keep redirects
inside WebView and wait for top-level page load before seeking the input;
its APK SHA-256 was
`4551c4e9edcc1ddee3791d4caeb2757136d225ca8bfb7fbebef99ba052fe3143` and
script SHA-256 `925d4c6dd08a072cbfed566478456f9a61d05ab0f93373f7219cf4d81f4da349`.
The instrumented native APK SHA-256 was
`10040cb67bafe21f4187ee96045f58208fd3b3a0fc2b9153135f9acdc021d862`.

The shared sample EPUB SHA-256 was
`95852307fe00567b0ddb1b7cfea0c574490cb0fdb94028ad2b5f6eccdc05a583`.
The web probe measured 194.5 ms from CDP file transfer/import initiation to
an observed visible DOM sentence, `Chapter 1.`. Native import-start to its
subsequent GPUI reader-frame callback took 116.8 and 115.1 ms. The native
first narration was `Chapter 1: The Beginning`. These operations have different
boundaries, storage contexts and displayed text, and neither proves physical
presentation; they must not be used as a direct speedup ratio.

For the exact text `The lighthouse shines brightly.`, the web worker delivered
complete PCM in 2,093.6 ms first and 1,681.2/1,580.2 ms for two later requests
in one initialized worker, each 53,760 samples at 24 kHz. A separate native
fixture (SHA-256
`5649156c154a564f80c45efbc679ae42710de93dee47dee5f04ed9146acb1f91`)
made that text the first native utterance. Leokani produced complete PCM in
1,881.8 ms. Phonon produced its first streamed chunk in 679.4 ms, complete PCM
in 5,408.2 ms, a structural CTC result 3,835.9 ms later, and first output-write
attempt at 9,252.8 ms from synthesis start. Its four ranges are structurally
valid, not acoustically validated. Web and native voices, frontends, models,
worker transport and durations differ; PCM generation or write attempt is not
proof of speaker output. Do not interpret these observations as model-quality
or phone-speed rankings.

Raw observations: [webview.json](webview.json), [native-sample.json](native-sample.json),
[native-leokani-matched.json](native-leokani-matched.json), and
[native-phonon-matched.json](native-phonon-matched.json). The WebView uses an
existing context with potentially warm browser/service-worker caches, not a
fresh Chrome context. The native sample runs use the benchmark's isolated
temporary library. Concurrent host activity and differing request boundaries
are material limitations.
