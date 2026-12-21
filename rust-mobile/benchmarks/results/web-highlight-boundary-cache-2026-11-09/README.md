# Web highlight boundary cache

The web reader previously encoded and grapheme-segmented the full sentence for
every word range. It now retains boundary maps for at most one sentence of up
to 65,536 UTF-8 bytes. Boundaries still have to be valid UTF-8 codepoint and
extended-grapheme boundaries; text above the limit uses the previous uncached
conversion. The cache is replaced when the sentence or Segmenter implementation
changes and cleared when playback clears the highlight. At the limit the two
typed boundary arrays occupy at most about 320 KiB; the sentence string and a
temporary encoded buffer are additional. The service-worker shell version was
raised from v34 to v35 so the updated module is included after a new worker
activates. This does not measure service-worker activation for existing users.

`node --test test-aligned-playback.mjs` passed 18 tests, including existing
Unicode and no-Segmenter CRLF cases, repeated sentence/cache clearing, emoji
clusters, lone surrogates, and oversized multibyte fallback. From
`rust-mobile/apps/web`, these focused suites also passed:

```sh
node --test test-aligned-playback.mjs test-word-aligner.mjs test-speech-controls.mjs test-audio-clock.mjs
```

A focused warmed Node v24.14.1 x86-64 Linux measurement on a shared AMD Ryzen
Threadripper 7970X used the same 2,400-character ASCII sentence and 1,000 range
lookups per run, with six alternating runs. The pre-change conversion median
was 171.889 ms (range 168.020–177.838); the current cached lookup median was
0.049 ms (range 0.048–0.153). Raw runs and host load are in [results.json](results.json);
[baseline.mjs](baseline.mjs) is the pre-change implementation. Reproduce with:

```sh
node rust-mobile/benchmarks/results/web-highlight-boundary-cache-2026-11-09/benchmark.mjs
```

This is a warm, same-sentence function microbenchmark on a highly optimizing
host JS runtime, not a browser render, cold lookup, end-to-end playback, audio
latency, battery, or Android phone measurement. It does not establish visual
smoothness or acoustic accuracy. Long text bypasses the cache; changing
sentences incurs a new encoding and segmentation pass. Host load and CPU
conditions were uncontrolled.

The synthetic Chromium integration initially could not start while temporary
storage quota was exhausted. After freeing an idle cache, it exposed a race in
the test: the test expected a sentence warning immediately after PCM was copied,
before the audio clock necessarily reached that sentence. The test now waits for
the scheduled warning, and `test-highlight-browser.mjs` passed its synthetic
highlight, Unicode, cancellation, and audio-clock checks. `test-offline.mjs` also
passed a fresh offline-shell and stored-EPUB reload. These used disposable
Chromium with local assets and no real audio. They do not test upgrading an
already-installed v34 service worker, a physical phone, or acoustic timing.

```sh
# From rust-mobile/apps/web, with a local Playwright Chromium:
BENCH_CHROMIUM_PATH=/path/to/chrome node test-highlight-browser.mjs
BENCH_CHROMIUM_PATH=/path/to/chrome node test-offline.mjs
```

SHA-256: `word-highlight.js`
`c7a0e072855ed024b74bd29ce334b74616ea2d6650f683fbb92ec7ec9c55e721`;
`baseline.mjs` `43e38959730bf67f63ee780c61d8e7d7c7be2a7eb7f3c0d130403e426f0f817d`;
`benchmark.mjs` `d320dd3945c1a6a8a8e4e6d307b85e4cfce1bab403f5e9f25e3644d96a895ca0`.
