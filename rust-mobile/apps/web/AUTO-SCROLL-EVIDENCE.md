# Web narration auto-scroll

The web reader now follows an experimental aligned word when it leaves the
viewport, or the active sentence when a narration segment changes and no word
range is available. It can be disabled; that preference is retained in local
storage. Default Phonon playback now reports individual sentence boundaries.
Scroll movement uses
instant browser scrolling, without an animation.

With the local Playwright Chromium (145), the following passed:

```sh
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/apps/web/test-auto-scroll-reader.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/apps/web/test-alignment-warning-reader.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/apps/web/test-highlight-browser.mjs
node --test rust-mobile/apps/web/test-speech-controls.mjs rust-mobile/apps/web/test-sleep.mjs
```

The first test imports the fixture EPUB through the browser reader and uses a
synthetic AudioContext and mock voice/alignment to check scrolling at word and
sentence changes, manual override, chapter navigation, and reload persistence.
The other browser tests exercise the warning and highlighting paths; the
Node suite covers playback controls and sleep timer behavior. No speaker audio,
word-boundary accuracy, phone performance, or user-perceived smoothness was
measured. The service worker cache version was subsequently advanced to v41
when the shared transcript mapper and generated WASM were updated; the
auto-scroll browser test passed again against that package.
