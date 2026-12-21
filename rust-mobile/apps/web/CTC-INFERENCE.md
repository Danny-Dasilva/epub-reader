# Experimental browser CTC inference

`ctc-inference.js` and its dedicated module worker support the reader's
optional, default-off experimental word-highlighting mode. They accept **already normalized** mono
16 kHz float32 PCM and return raw CTC logits. They do not normalize speech,
map source text, decode word intervals, schedule highlights, or establish
acoustic timing accuracy. Default playback does not start this worker unless
experimental word highlighting is enabled.

`new CtcInference().infer(samples, { signal })` admits one request at a time.
Input is limited to 400–320,000 finite float samples (25 ms–20 s); it is copied
before transfer so the caller retains its array. An `AbortSignal` terminates
the worker and rejects the request with `AbortError`; a later request creates
and loads a fresh worker. `close()` also terminates it. Worker termination is
the cancellation boundary: ONNX inference itself is not cooperatively
interruptible. Output is `{ frames, vocab: 32, scores: Float32Array }` with a
validated shape and finite logits. The model and runtime may consume far more
memory than the bounded input and output buffers.

The worker requires these **same-origin** assets relative to `apps/web/`:

* `assets/ctc/model_uint8.onnx`, exactly 95,286,046 bytes and SHA-256
  `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.
  The worker rejects mismatched sizes, truncated bodies, and wrong hashes.
* `vendor/onnxruntime-web/ort.min.mjs`,
  `ort-wasm-simd-threaded.jsep.mjs`, and
  `ort-wasm-simd-threaded.jsep.wasm`, from ONNX Runtime Web **1.23.2**. The
  worker checks the runtime-reported version and requests the WASM backend
  with one thread. Do not mix runtime JavaScript and WASM from different
  versions. Deployments should verify the exact package artifacts before
  staging; the worker verifies the model, not each runtime asset.

For the installed repository copy of ONNX Runtime Web 1.23.2 used by the
integration test, the asset hashes are:

| File | SHA-256 |
| --- | --- |
| `ort.min.mjs` | `6dc76578151f32fab9e44896b189d68a34ce36092b41155f9f797478cebbc4b2` |
| `ort-wasm-simd-threaded.jsep.mjs` | `c7b70c8003f077c62849e15275d0b1f1d1cf1a6dfc63b967400567c7224bfdbe` |
| `ort-wasm-simd-threaded.jsep.wasm` | `ac0d8f1cfbf2732420ad78a86072b8507253c63885a61c3fd640b3055256d31d` |

For a local, explicitly provisioned development environment from the repository
root, after checking the model's license:

```sh
node rust-mobile/apps/web/stage-ctc.mjs
```

The script checks the listed source hashes before copying, verifies each
temporary copy, and refuses to replace conflicting destination files. It can
be rerun when the destination files already match. It does not download assets.
`node --test apps/web/test-stage-ctc.mjs` from `rust-mobile/` exercises staging
and conflict handling with temporary files.

The existing `build.sh` and service worker do **not** stage or cache these
assets. Offline use requires explicit, quota-aware installation and a tested
cache/invalidation policy; experimental highlighting makes no offline claim. The
benchmark test server routes the model and runtime directly from already
staged repository files, without copying them into the app bundle. A normal
deployment must satisfy model and asset license requirements separately.

From `apps/web/`, `node --test test-ctc-inference.mjs` checks input bounds,
single-flight behavior, cancellation and stale-result handling with a fake
worker. With the root `onnxruntime-web` 1.23.2 dependency, staged model and
`BENCH_CHROMIUM_PATH` when needed, `node test-ctc-inference-browser.mjs`
runs the real model in a local Chromium worker, compares logits with retained
WASM output and rejects a modified model. This is not a phone performance,
listening, or human word-boundary test.
