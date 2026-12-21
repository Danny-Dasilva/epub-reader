# Incremental Leokani web playback

The first long-sentence implementation synthesized and joined all PCM before
sending it to the player. Moreover, the aligned player still rejected a
sentence above 20 seconds, even though the worker allowed 60 seconds. The
reader now pulls one worker chunk at a time; each chunk has local validated
word ranges, and the next is requested only after the player accepts the
previous one. An oversized model result retries only its undelivered chunk,
so earlier audio is not replayed. If a later chunk fails, the player drains
already-scheduled audio and reports that the sentence did not finish.

The limits remain 400 input tokens and 20 seconds per model call, and 16
chunks / 60 seconds per sentence. PCM can still be held in the current worker
result and scheduled Web Audio buffers; model allocations and total process
memory are not bounded by these limits. Model context resets at chunk cuts.
No audible seam quality, word-boundary accuracy, speaker latency, mobile CPU
or memory result is implied.

On one shared Linux Chromium 145 run, a synthetic 480-token phrase using the
pinned real frontend and model produced three delivered chunks, 897,000 finite
samples and 60 ordered source ranges. The first delivered chunk arrived after
2,473 ms and the full request completed in 3,460 ms. These are a single
uncontrolled run including model startup, not a benchmark distribution or a
physical-phone result. A prior worker in the same page had already loaded the
assets, and browser/OS caches may be warm. [Raw output](result.json) and [source/asset hashes](hashes.sha256)
are retained; the recorded hashes matched after the test.

The following passed from `rust-mobile`:

```sh
node --test apps/web/test-leokani-chunks.mjs apps/web/test-leokani-client.mjs \
  apps/web/test-aligned-playback.mjs apps/web/test-speech-controls.mjs \
  apps/web/test-aligned-boundary-race.mjs apps/web/test-leokani-stream-chapter.mjs \
  apps/web/test-sleep.mjs apps/web/test-chapter-gate.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-leokani-long-browser.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-leokani-retry-browser.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-leokani-reader.mjs
```

The real-model test verifies finite output, ordered in-bounds ranges and
cancellation of both an in-flight request and a pending next chunk after one
chunk was delivered. A mocked-model browser test forces an
oversized second chunk and verifies the first inference is not repeated. Unit
tests cover backpressure, a failure after earlier PCM, stale callbacks between
chunks, and end-of-chapter sleep after both chunks. The reader test uses a fake
audio output. These checks do not establish perceptual smoothness or timing
against independently labeled speech. The service-worker shell cache is v47.
