# Long Leokani sentences in the web reader

The web worker now splits over-limit phoneme streams at safe whitespace,
retaining their exact sequence. If complete, structurally validated source
provenance is available, the worker keeps word mappings within chunks and
offsets their model-derived intervals onto the combined PCM. If provenance
is incomplete or cannot be validated, audio continues but word highlighting
is withheld for the long sentence. This check does not establish when words
are audible.

Each model call has at most 400 input tokens and at most 1,600 output frames
(20 seconds at 24 kHz). When a call produces too many output frames, the
worker discards its unsubmitted results and retries the sentence using smaller
safe chunks. A sentence is limited to 16 chunks and 1,440,000 output samples
(60 seconds). Unsplittable phrases, unsupported phonemes and exceeded bounds
produce an error. The bounds do not cap ONNX or eSpeak memory, temporary model
outputs, retry allocation peaks or total process memory. The initial version
buffered and copied multi-chunk audio before scheduling; it was subsequently
replaced with [incremental delivery](../leokani-web-streaming-2026-11-09/README.md). Splitting resets model
context; transition naturalness, timing accuracy and phone performance are not
validated.

On one local Linux x86-64 Chromium 145 run with the actual pinned eSpeak WASM
and Leokani model, 60 repetitions of `lighthouse` produced 480 model phoneme
tokens and 897,000 finite samples. All 60 returned model-derived word ranges
were ordered, within the combined PCM, and mapped to the corresponding source
bytes; a later range began beyond 480,000 samples. This is a synthetic stress
case with repetitive text, not an acoustic word-boundary evaluation. A second
check loaded a warm worker, started the same long request, and confirmed that
closing the client rejected the outstanding request with `AbortError`. It did
not measure exact worker termination latency. A separate over-400-token
passage with incomplete provenance produced audio and correctly withheld all
word ranges with an unavailable-highlighting warning.

The initial run before adaptive retry failed with an oversized model output;
the successful run above uses the retry path. The source/asset hashes for the
final checks are in [hashes.sha256](hashes.sha256). The service-worker shell
cache is v46.

From `rust-mobile`, with verified local Leokani assets staged:

```sh
node --test apps/web/test-leokani-chunks.mjs apps/web/test-leokani-timing.mjs \
  apps/web/test-leokani-decoder.mjs apps/web/test-leokani-client.mjs \
  apps/web/test-speech-controls.mjs apps/web/test-aligned-playback.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-leokani-long-browser.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-leokani-reader.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-offline.mjs
```

Those checks passed locally. They cover planning, malformed/incomplete mapping,
long real-model inference, cancellation, existing short-reader controls and
offline shell loading. No speaker audio or representative phone was tested.
