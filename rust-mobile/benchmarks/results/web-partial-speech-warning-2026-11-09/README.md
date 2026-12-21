# Warning for partial unaligned web speech

In experimental aligned playback, a synthesis failure after producing valid
buffered PCM causes the existing error path to play that partial PCM without
word ranges, then report the synthesis error after the scheduled audio drains.
Previously the partial segment carried no warning, so its Web Audio callback
could clear a prior alignment warning while playing unhighlighted audio. The
partial segment now carries `Word highlighting unavailable for incomplete
speech.` until the existing failure status is reported. Any already-known
warning takes precedence. No missing timing is estimated, and cancellation and
PCM/error ordering are unchanged. The offline shell cache version is v37.

From `rust-mobile/apps/web`, `node test-speech-controls.mjs` passed 18 tests,
including the new fake-audio-clock case: no warning or presented segment before
its scheduled start, the partial warning during presentation, and the original
synthesis error only after its queued audio drains. `node --test
test-aligned-playback.mjs test-speech-controls.mjs test-audio-clock.mjs
test-sleep.mjs` passed, including non-finite PCM and queue behavior. Local
Chromium `test-highlight-browser.mjs` and `test-offline.mjs` also passed using
`BENCH_CHROMIUM_PATH=/tmp/epub-reader-playwright/chromium-1208/chrome-linux64/chrome`.
These browser tests use synthetic data and do not exercise this exact model
failure end-to-end; the precise failure timing is verified with the fake Web
Audio clock. This does not establish speech quality, acoustic timing, physical
Android behavior, or an installed v36 service worker's upgrade behavior.
