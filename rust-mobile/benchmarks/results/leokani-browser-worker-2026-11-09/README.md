# Browser Leokani worker measurement

On 2026-11-09, three fresh Chromium 145 browser contexts on a shared Linux
Threadripper 7970X ran the actual web reader's Leokani worker on the same
30-word [sentence](../matched-long-sentence-2026-11-09/input.txt) used in the
earlier product comparison. Each context created a fresh worker and issued
three requests to it. The first request, including frontend and model loading,
took 1,226.9–1,260.7 ms to complete PCM delivery; the six subsequent requests
took 472.6–504.0 ms. Every output contained 240,600 samples at 24 kHz (10.025
seconds). [Raw measurements](run.json) and [input hashes](hashes-before.txt)
are retained; all recorded files matched those hashes after the run.

The earlier [existing-app worker measurement](../matched-long-sentence-2026-11-09/README.md)
used the same text but was a separate run with a different model, voice,
frontend and worker. It reported 3,803.5–4,377.8 ms for its first complete
waveform after model initialization, with 10.24 seconds of output. These runs
were not interleaved, load and temperature were uncontrolled, and the Leokani
first request includes model loading; do not treat the numbers as a controlled
speedup or as equivalent-work measurements. OS and browser caches may have
been warm. No audio output, sound quality, word alignment, battery usage or
Android performance was measured. The worker result timing ends when PCM is
received by the page, not when a speaker plays it.

From the repository root, after staging the verified Leokani assets:

```sh
BENCH_TTS_TEXT="$(cat rust-mobile/benchmarks/results/matched-long-sentence-2026-11-09/input.txt)" \
BENCH_CHROMIUM_PATH=/path/to/chromium \
node rust-mobile/benchmarks/web-leokani-worker.mjs > /tmp/leokani-browser-run.json
```

The harness uses an ephemeral loopback server and fresh browser contexts; it
does not use the reader's UI or service worker. The `firstFromWorkerCreationMs`
field additionally includes a finite-sample scan after delivery, while each
`elapsedMs` ends before that scan. Three trials are not a performance
distribution.
