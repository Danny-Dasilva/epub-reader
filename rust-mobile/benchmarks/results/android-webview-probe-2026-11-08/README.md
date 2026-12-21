# Exploratory Android WebView run of the current web app

On 2026-11-08 an isolated Android 15 `reader-test` emulator ran the existing
Next.js production build on a local server through a small, separately
installed debug WebView application. Chrome remained at its first-run screen;
no Chrome terms were accepted and no user or emulator data was cleared. This
WebView was version 124.0.6367.219, not Chrome. The emulator was x86-64 with
ARM64 translation for native code, host GPU rendering and no audio output.

`run.json` records one trial. The sample EPUB was 2,905 bytes, SHA-256
`95852307fe00567b0ddb1b7cfea0c574490cb0fdb94028ad2b5f6eccdc05a583`.
The probe used a raw CDP page target because Playwright's
`chromium.connectOverCDP` failed at `Browser.setDownloadBehavior`: Android
WebView reported that browser-context management is unsupported. The probe
therefore uses the existing WebView context, **not** the fresh incognito
context required by the normal Chrome benchmark. Service-worker, browser,
model, filesystem and server caches may be warm. The WebView package is a
separate test app, not the native reader and not a production product.

Navigation to an attached file input took 249 ms; transfer of the EPUB into
the page, import, navigation and observation of the first visible sentence
took 1,500 ms on the controller clock. The visible first sentence was
`Chapter 1.`; the native benchmark's first narration is
`Chapter 1: The Beginning`, so the two paths have not established display or
narration parity. A fresh actual app TTS worker, using its app-provided
initialization, reported WASM backend and synthesized the exact text
`The lighthouse shines brightly.` three times: 2,459, 1,844 and 1,683 ms to
complete worker PCM delivery, 53,760 mono samples at 24 kHz each. These
timings include worker message delivery and do not measure audible output.
The probe did not measure the reader UI's own first speech request.

The native `reader_ready` event occurs on a subsequent GPUI frame after import,
whereas this probe waits for a DOM element with nonzero bounds and includes a
CDP transfer; neither establishes a physically presented frame. Native model
PCM timestamps do not necessarily include identical message transport, and
the native voices differ from the existing web Inflect voice in architecture,
quality and duration. Do **not** turn these observations into a speedup claim:
the samples are single non-interleaved product runs, cache state and host load
are uncontrolled, and the emulator is not a phone. Human listening, acoustic
word annotations, output latency and Android energy are unmeasured.

The later [native smoke results](../android-matched-webview-smoke/) use the
same exact speech text, with one Leokani and one Phonon trial. Their EPUB is a
different, modified fixture. A separate [native import trial](../android-matched-webview-smoke/leokani-sample.json)
used the same sample EPUB as this WebView run and reported 118 ms from its
own import-start event to its reader-ready event. The operation boundaries,
storage/cache state, visible content and number of observations differ, so
these figures do not support an end-to-end speed ratio. Native `first_pcm` is
a full sentence for Leokani and a first
streamed chunk for Phonon; this WebView worker's reported time is complete
PCM delivered through a worker message. The native Phonon output-write event
additionally follows full-sentence alignment. These boundaries must remain
separate when inspecting the raw records.

For orientation, the native Leokani trial reported 1,908 ms to complete PCM;
Phonon reported 681 ms to first chunk, 5,527 ms to complete PCM, and 9,430 ms
to first output-write attempt. The three WebView values above are the first
and two later in-process requests, while each native result is one initial
request in its own process. Different voices, audio durations, order and
runtime conditions make them exploratory product observations, not a ranked
performance result.

Build provenance: the served `.next/BUILD_ID` was
`nLU48FOhLvIKxXwkgQcJn`; the repository HEAD was
`366d8431c0e434bcafa5868b0eb23f175955c7b3` with untracked files, but the
exact source state of that existing build cannot be proven from its BUILD_ID.
`hashes.txt` records post-run hashes of the probe APK, probe script, and local
Inflect Sky v3 model/config/WASM files. These hashes were not captured both
before and after the run and do not prove the build's compiled voice choice.

To repeat this exploratory probe, build the debug probe with the Android SDK
and cached Gradle plugins, run the existing app at `127.0.0.1:3417`, install
and start the probe, reverse port 3417 to the selected emulator, and forward
an available local port to that probe's `webview_devtools_remote_<pid>` socket.
Then set `PROBE_CDP` if needed and run `node
rust-mobile/benchmarks/android-webview-probe/probe.mjs e2e/fixtures/sample.epub`.
This does not replace the strict Chrome/native acceptance harness.
