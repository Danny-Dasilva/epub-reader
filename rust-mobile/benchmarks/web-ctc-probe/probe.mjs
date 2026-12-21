// Local-only browser runtime compatibility test against native logits.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { stat, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const [prepared, model] = process.argv.slice(2).map(path => path && resolve(path));
if (!prepared || !model) throw new Error('usage: node probe.mjs PREPARED_DIR MODEL_ONNX');
const dist = resolve('node_modules/onnxruntime-web/dist');
const files = new Map([
  ['/ort.mjs', [resolve(dist, 'ort.min.mjs'), 'text/javascript']],
  ['/ort-wasm-simd-threaded.mjs', [resolve(dist, 'ort-wasm-simd-threaded.mjs'), 'text/javascript']],
  ['/ort-wasm-simd-threaded.wasm', [resolve(dist, 'ort-wasm-simd-threaded.wasm'), 'application/wasm']],
  ['/ort-wasm-simd-threaded.jsep.mjs', [resolve(dist, 'ort-wasm-simd-threaded.jsep.mjs'), 'text/javascript']],
  ['/ort-wasm-simd-threaded.jsep.wasm', [resolve(dist, 'ort-wasm-simd-threaded.jsep.wasm'), 'application/wasm']],
  ['/model.onnx', [model, 'application/octet-stream']],
  ['/input.f32', [resolve(prepared, 'input.f32'), 'application/octet-stream']],
  ['/native.f32', [resolve(prepared, 'native-logits.f32'), 'application/octet-stream']],
  ['/manifest.json', [resolve(prepared, 'manifest.json'), 'application/json']],
]);
const server = createServer(async (req, res) => {
  if (req.url === '/') { res.writeHead(200, { 'content-type': 'text/html' }); res.end('<!doctype html><title>Local CTC probe</title>'); return; }
  const file = files.get(req.url);
  if (!file) { res.writeHead(404); res.end(); return; }
  try { const size = (await stat(file[0])).size; res.writeHead(200, { 'content-type': file[1], 'content-length': size }); createReadStream(file[0]).pipe(res); }
  catch { res.writeHead(500); res.end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const result = await page.evaluate(async () => {
    const ort = await import('/ort.mjs');
    ort.env.wasm.numThreads = 1;
    ort.env.wasm.wasmPaths = '/';
    const manifest = await (await fetch('/manifest.json')).json();
    const input = new Float32Array(await (await fetch('/input.f32')).arrayBuffer());
    const native = new Float32Array(await (await fetch('/native.f32')).arrayBuffer());
    const start = performance.now();
    const session = await ort.InferenceSession.create('/model.onnx', { executionProviders: ['wasm'] });
    const loaded = performance.now();
    const output = await session.run({ input_values: new ort.Tensor('float32', input, [1, input.length]) });
    const finished = performance.now();
    const actual = output.logits;
    if (actual.dims.join(',') !== manifest.logit_shape.join(',') || actual.data.length !== native.length) throw new Error('native and browser output shapes differ');
    let max = 0, sum = 0, nonfinite = 0, argmaxDifferences = 0;
    for (let i = 0; i < native.length; i++) {
      const difference = Math.abs(native[i] - actual.data[i]);
      if (!Number.isFinite(difference)) nonfinite++;
      else { max = Math.max(max, difference); sum += difference; }
    }
    const width = actual.dims[2];
    for (let row = 0; row < actual.dims[1]; row++) {
      let n = 0, b = 0;
      for (let col = 1; col < width; col++) {
        if (native[row * width + col] > native[row * width + n]) n = col;
        if (actual.data[row * width + col] > actual.data[row * width + b]) b = col;
      }
      if (n !== b) argmaxDifferences++;
    }
    return { shape: actual.dims, loadMs: loaded - start, inferenceMs: finished - loaded,
      maxAbsoluteDifference: max, meanAbsoluteDifference: sum / native.length, nonfinite, argmaxDifferences,
      logits: Array.from(actual.data),
      onnxruntimeWeb: ort.env.versions?.web ?? null };
  });
  const bytes = Buffer.alloc(result.logits.length * 4);
  result.logits.forEach((value, index) => bytes.writeFloatLE(value, index * 4));
  await writeFile(resolve(prepared, 'browser-logits.f32'), bytes);
  delete result.logits;
  console.log(JSON.stringify(result, null, 2));
} finally { await browser.close(); await new Promise(resolve => server.close(resolve)); }
