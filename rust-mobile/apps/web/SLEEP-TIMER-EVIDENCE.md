# Web sleep timer: verification evidence

The minute timer counts the speech intervals presented by the Web Audio clock.
It accounts for the last rendered interval when a timer callback runs after a
pause and before an audio context is discarded on seek, stop, or completion.
The replacement context starts with a fresh clock. The web shell cache was
updated to `narrator-rust-web-shell-v38` to ship the changed files (currently
`v39` after the subsequent highlight pause-wait change).

The following commands passed from `rust-mobile/apps/web`:

```sh
node test-sleep.mjs
node test-audio-clock.mjs
node test-chapter-gate.mjs
node test-speech-controls.mjs
BENCH_CHROMIUM_PATH=/tmp/epub-reader-playwright/chromium-1208/chrome-linux64/chrome node test-minute-sleep-reader.mjs
BENCH_CHROMIUM_PATH=/tmp/epub-reader-playwright/chromium-1208/chrome-linux64/chrome node test-chapter-sleep-reader.mjs
```

The Chromium executable path is specific to the test machine; omit the
variable when Playwright's default Chromium is installed. Chromium required
permission to use local sockets outside the execution sandbox on this machine.

The minute-timer browser test uses the repository's synthetic EPUB fixture,
synthetic PCM, and a manually advanced fake AudioContext. It renders 100
seconds, seeks before a timer tick, renders 200 seconds in a new context,
pauses, and then runs the delayed callback; the five-minute timer expires.
Unit tests also cover loading, pauses, context reset, and chapter-timer rules.
The chapter browser integration separately exercises the chapter cutoff.

This is functional evidence, not a performance benchmark. It does not measure
actual audio output, browser background throttling, device latency, listening
quality, word-timestamp accuracy, or Android behavior. Minute timers are
checked periodically and therefore do not provide a sample-exact cutoff.
