// Experimental local-only acoustic inference. This worker does not produce
// words or timestamps and is not wired into playback or the reader UI.
const MODEL_BYTES = 95_286_046;
const MODEL_SHA256 = 'cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3';
const MAX_SAMPLES = 16_000 * 20;
let session;
let busy = false;

async function verifiedModel() {
  const response = await fetch(new URL('./assets/ctc/model_uint8.onnx', import.meta.url));
  if (!response.ok || !response.body) throw new Error('CTC model is not available locally');
  const length = response.headers.get('content-length');
  if (length !== null && Number(length) !== MODEL_BYTES) throw new Error('unexpected CTC model size');
  const bytes = new Uint8Array(MODEL_BYTES);
  const reader = response.body.getReader();
  let offset = 0;
  let drained = false;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) { drained = true; break; }
      if (offset + value.byteLength > bytes.length) throw new Error('CTC model exceeds pinned size');
      bytes.set(value, offset);
      offset += value.byteLength;
    }
  } finally {
    if (!drained) await reader.cancel().catch(() => {});
    reader.releaseLock();
  }
  if (offset !== bytes.length) throw new Error('truncated CTC model');
  const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  const hex = Array.from(digest, byte => byte.toString(16).padStart(2, '0')).join('');
  if (hex !== MODEL_SHA256) throw new Error('CTC model checksum mismatch');
  return bytes;
}

self.onmessage = async ({ data }) => {
  const { id, type } = data ?? {};
  if (!Number.isSafeInteger(id) || id < 1 || !['init', 'infer'].includes(type)) return;
  if (busy) { self.postMessage({ id, error: 'CTC worker is busy' }); return; }
  busy = true;
  try {
    if (type === 'init') {
      if (!session) {
        const ort = await import('./vendor/onnxruntime-web/ort.min.mjs');
        if (ort.env.versions.web !== '1.23.2') throw new Error('unexpected ONNX Runtime Web version');
        ort.env.wasm.numThreads = 1;
        ort.env.wasm.wasmPaths = new URL('./vendor/onnxruntime-web/', import.meta.url).href;
        const model = await verifiedModel();
        session = await ort.InferenceSession.create(model, { executionProviders: ['wasm'] });
      }
      self.postMessage({ id, ready: true });
    } else {
      if (!session) throw new Error('CTC worker is not initialized');
      const samples = data.samples;
      if (!(samples instanceof Float32Array) || samples.length < 400 || samples.length > MAX_SAMPLES ||
          samples.some(value => !Number.isFinite(value))) throw new Error('invalid normalized 16 kHz PCM');
      const ort = await import('./vendor/onnxruntime-web/ort.min.mjs');
      const input = new ort.Tensor('float32', samples, [1, samples.length]);
      let result;
      try {
        result = await session.run({ input_values: input });
        const logits = result.logits;
        if (!logits || logits.type !== 'float32' || logits.dims.length !== 3 || logits.dims[0] !== 1 ||
            logits.dims[1] < 1 || logits.dims[1] > 1000 || logits.dims[2] !== 32 ||
            logits.data.length !== logits.dims[1] * 32 || logits.data.some(value => !Number.isFinite(value))) {
          throw new Error('invalid CTC model output');
        }
        // Copy out of runtime-managed memory before transferring to the caller.
        const scores = new Float32Array(logits.data);
        self.postMessage({ id, frames: logits.dims[1], vocab: 32, scores }, [scores.buffer]);
      } finally {
        input.dispose();
        if (result) for (const tensor of Object.values(result)) tensor.dispose();
      }
    }
  } catch (error) {
    self.postMessage({ id, error: error instanceof Error ? error.message : String(error) });
  } finally { busy = false; }
};
