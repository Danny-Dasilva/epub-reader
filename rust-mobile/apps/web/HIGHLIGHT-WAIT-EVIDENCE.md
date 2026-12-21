# Paused word-highlight wait

Experimental sentence highlighting previously polled the audio clock every
25 ms per queued sentence while the AudioContext was suspended. Those
callbacks now wait for `statechange` and wake on resume or playback abort.
The web shell cache was `narrator-rust-web-shell-v39` for the original test.

The following passed from `rust-mobile/apps/web`:

```sh
node test-speech-controls.mjs
node test-aligned-playback.mjs
node test-sleep.mjs
BENCH_CHROMIUM_PATH=/tmp/epub-reader-playwright/chromium-1208/chrome-linux64/chrome node test-highlight-browser.mjs
```

The timer test uses a synthetic suspended EventTarget and verifies no timer
is scheduled while waiting, plus prompt resume and cancellation. The browser
integration uses a real Chromium AudioContext with synthetic speech and
alignment: it checks that the word stays highlighted through pause and
subsequently clears after resume. The Chromium path is local to the test
machine; Playwright's default Chromium can be used instead.

The same state-aware wait was subsequently applied to default-playback start
callbacks, producer backpressure, and normal/error audio drains. The
`test-speech-controls.mjs` suite verifies that paused normal and error drains
stop scheduling recurring timers, that resume completes the normal drain, and
that Stop cancels the error drain. These checks use a synthetic audio clock;
they do not measure battery use, CPU time or mobile performance. Running
playback still uses periodic polling. The test does not validate alignment
accuracy or perceptual audio quality. The service-worker cache is now v48.
