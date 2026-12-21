# Experimental whole-utterance alignment

`WordAligner` combines the initialized Rust browser core, the pinned Phonon
normalizer/source mapper, 24→16 kHz preprocessing, the CTC model worker and
the shared Rust token decoder. See [CTC-INFERENCE.md](CTC-INFERENCE.md) for
the required same-origin model and ONNX Runtime Web assets. The 91 MiB model
and the runtime can consume substantially more memory than the bounded input.

```js
import init, * as core from './pkg/reader_web.js';
import { WordAligner } from './word-aligner.js';

await init();
const aligner = new WordAligner({ core });
const controller = new AbortController();
try {
  const words = await aligner.align(text, monoPcmAt24000Hz, { signal: controller.signal });
  // Each item has sourceStart/sourceEnd in UTF-8 bytes and
  // startFrame/endFrame in half-open 24 kHz sample frames.
} finally {
  aligner.close();
}
```

The opt-in reader mode calls this through a separate alignment worker so
normalization and preprocessing do not run on the UI thread. It synthesizes
one sentence per request, which may change prosody and add waiting between
sentences. Missing assets or alignment failures leave audio playing without
guessed word timings. The feature is off by default and its CTC estimates are
not validated against human acoustic labels.

The caller must pass text corresponding exactly to the supplied PCM and
convert UTF-8 byte ranges to JavaScript string/DOM positions safely. It must
not infer word timings from unsupported input or partial inference. Input is
limited to 25 ms–20 seconds of finite 24 kHz PCM and 65,536 UTF-8 bytes;
normalization rejects ambiguous source provenance. Adjacent model words that
map to the same source range are merged across their CTC gaps. Aborting the
signal terminates the inference worker; synchronous normalization and audio
preprocessing are not preemptible once running. This API does not perform
speech synthesis, alignment scheduling, or speaker-latency correction.

From `apps/web`, `node test-word-aligner.mjs` runs bounded-input, source-range,
grouping, and cancellation tests. After building the web WASM and staging the
model, `node test-word-aligner-browser.mjs` runs a local browser test using
one retained Phonon waveform and compares structural results with native
alignment. This single example is not independent acoustic ground truth.
