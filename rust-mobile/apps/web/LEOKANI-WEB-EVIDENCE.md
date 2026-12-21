# Experimental Leokani playback in the web reader

The reader offers Leokani as an explicit experimental voice. Each playback
session starts a dedicated worker, loads the full-data eSpeak WASM and the
instrumented Leokani model, and synthesizes one sentence at a time. Stop,
chapter navigation and voice changes terminate that worker; pause suspends the
Web Audio context. The next sentence can be synthesized ahead, with scheduling
backpressure inherited from the existing player. Optional experimental word
highlighting maps the model's token durations to conservative source ranges;
unsupported or partial provenance produces a warning without dropping audio.
The intervals are model estimates and have not been checked against speech.
Longer sentences are split at phoneme whitespace without cutting a mapped
source group. Each inference is limited to 400 tokens and 20 seconds of
output; an oversized chunk is retried with smaller safe chunks before that
chunk is submitted. Playback pulls one chunk at a time and can stream past
60 seconds. The single-response diagnostic API caps collection at 16 chunks
and 60 seconds of PCM. A later failure can follow earlier audio. Long sentences lacking complete validated provenance play with word
highlighting unavailable. Unknown phonemes, unsplittable phrases, malformed
output and exceeded limits produce a visible error. These limits do not bound
model/runtime allocations or temporary retry buffers. Each split resets model
context, and perceptual seam quality remains unverified.

The pinned full-data eSpeak and model/runtime assets were staged locally using
`stage-leokani.sh`; the smaller English-only eSpeak bundle is rejected by hash
because it can omit text in other scripts. The experimental frontend mapping
is used for word timing when it passes the structural checks described below.
The optional service-worker cache is populated only on use and may fail if
browser storage is unavailable.

From `rust-mobile`, the following passed on Linux with Chromium 145:

```sh
node --test apps/web/test-leokani-client.mjs apps/web/test-speech-controls.mjs apps/web/test-sleep.mjs apps/web/test-chapter-gate.mjs apps/web/test-aligned-playback.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-leokani-reader.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-auto-scroll-reader.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-offline.mjs
```

The browser integration imports a synthetic EPUB, runs the real WASM frontend
and ONNX model, and sends PCM to a fake AudioContext. It covers pause/resume,
voice switching, stopping during model startup, chapter navigation during
startup, and recovery from a missing staged module. It does not play through a
physical speaker, establish perceptual quality, verify the naturalness of
sentence seams, validate word alignment, or measure Android device performance.
The broader frontend comparisons and their limitations are in the
[prototype report](../../benchmarks/results/leokani-espeak-wasm-2026-11-09/README.md).

## Model-duration highlighting

With highlighting enabled, the worker validates the duration tensor against
the model token count and output frames. It maps complete provenance groups to
300-sample token intervals, withholds malformed or incomplete groups, and
reports a warning for partial or unavailable mappings. The existing Web Audio
rendering clock schedules the highlight callbacks. Ranges use source UTF-8 byte
offsets and the DOM painter verifies grapheme boundaries. These checks do not
establish when the words are audible; speaker and Bluetooth latency are not
measured.

A bounded recovery path can also return partial ranges for independently
matched pieces when their phonemes exactly reconstruct the full contextual
output. These additional ranges are not native-mapper parity or acoustic
validation; the partial warning remains visible. It is enabled only when word
highlighting is selected. See the [recovery evidence](../../benchmarks/results/leokani-web-partial-cut-2026-11-09/README.md).

The following passed after this integration (Chromium used a fake audio
device):

```sh
node --test apps/web/test-leokani-timing.mjs apps/web/test-leokani-client.mjs apps/web/test-aligned-playback.mjs apps/web/test-speech-controls.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-leokani-reader.mjs
```

The browser test runs the real frontend and model on a synthetic sentence,
checks four structurally bounded ranges, advances a fake audio clock into the
first interval, and observes “The” painted through the CSS Highlight API. It
does not validate acoustic word boundaries or perceptual smoothness. The web
shell cache was subsequently advanced to v45, including the timing module,
updated decoder and partial-recovery frontend.
