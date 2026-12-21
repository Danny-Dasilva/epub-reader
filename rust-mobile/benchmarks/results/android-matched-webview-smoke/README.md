# Same-text native emulator checks for WebView investigation

On 2026-11-08, the instrumented `app-benchmark-progress-order.apk` was
installed using `adb install -r --abi arm64-v8a` on the isolated Android 15
x86_64 `reader-test` emulator with ARM64 translation, host GPU rendering and
no audio output. No app or emulator data was cleared. The installed APK SHA-256
was `b9c151659238a72f8268e637e6157ebbbe99db277d341390a3b1661ec58af3a6`.
The companion normal debug APK was built from the same workspace, SHA-256
`1fa4f91076e73dbaa46d5afe9613b0fcad915bfeab5340aa684c90e9fb72598c`;
only the instrumented APK was used below.

For [Leokani](leokani.json) and [Phonon](phonon.json), one native trial each
imported [matched.epub](matched.epub), SHA-256
`5649156c154a564f80c45efbc679ae42710de93dee47dee5f04ed9146acb1f91`.
The captured `synthesis_start` event for **both** voices was exactly `The
lighthouse shines brightly.`, matching the separately run WebView worker
request. Leokani generated 58,800 frames and Phonon generated 55,680 frames
at 24 kHz; Phonon returned four structurally valid display intervals.

These single translated-emulator observations recorded native synthesis start
to first generated PCM at 1,908 ms for Leokani and 681 ms for Phonon; first
output-write attempts were 1,915 ms and 9,430 ms respectively. These events
have different meanings: Leokani emits a complete phrase, while Phonon
generates chunks and waits for complete synthesis and alignment before writing.
An output write attempt is not evidence that samples were heard. Voice model,
frontend, runtime, caching, scheduling and load also differ from the WebView
worker, so do not interpret the numbers as a like-for-like performance ratio
or phone measurement.

Separately, [leokani-sample.json](leokani-sample.json) imported the exact
`e2e/fixtures/sample.epub` used by the WebView investigation, SHA-256
`95852307fe00567b0ddb1b7cfea0c574490cb0fdb94028ad2b5f6eccdc05a583`.
Native `import_start` to `reader_ready` was 117.855 ms in this one run.
Its first narrated sentence was `Chapter 1: The Beginning`, not the matched
speech phrase. Native import and WebView's file-selection/render event measure
different code, work and state; without equivalent cache and timing boundaries
this is not a valid end-to-end speedup comparison. The modified `matched.epub`
is not the same file as that sample and must not be used for a same-fixture
import claim.

All checks are functional emulator observations. No physical-device
performance, audio output, sentence-transition quality or acoustic boundary
accuracy was measured. Raw run JSON includes events and environment data.
