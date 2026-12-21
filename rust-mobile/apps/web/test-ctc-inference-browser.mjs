// Real-model local worker test. Requires the explicitly staged native CTC
// model and the repository's pinned onnxruntime-web package.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { Transform } from 'node:stream';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const repo = resolve(root, '../../..');
const dist = resolve(repo, 'node_modules/onnxruntime-web/dist');
const evidence = resolve(root, '../../benchmarks/results/web-ctc-compatibility-2026-11-08');
const files = new Map([
  ['/ctc-inference.js', [resolve(root, 'ctc-inference.js'), 'text/javascript']],
  ['/ctc-inference.worker.js', [resolve(root, 'ctc-inference.worker.js'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort.min.mjs', [resolve(dist, 'ort.min.mjs'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.mjs', [resolve(dist, 'ort-wasm-simd-threaded.jsep.mjs'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.wasm', [resolve(dist, 'ort-wasm-simd-threaded.jsep.wasm'), 'application/wasm']],
  ['/assets/ctc/model_uint8.onnx', [resolve(root, '../../models/wav2vec2-ctc/model_uint8.onnx'), 'application/octet-stream']],
  ['/input.f32', [resolve(evidence, 'input.f32'), 'application/octet-stream']],
  ['/expected.f32', [resolve(evidence, 'browser-logits.f32'), 'application/octet-stream']],
]);
let corruptModel = false;
const server = createServer(async (req, res) => {
  if (req.url === '/') { res.writeHead(200, { 'content-type': 'text/html' }); res.end('<!doctype html><title>CTC worker test</title>'); return; }
  const file = files.get(req.url);
  if (!file) { res.writeHead(404); res.end(); return; }
  try {
    const size = (await stat(file[0])).size;
    res.writeHead(200, { 'content-type': file[1], 'content-length': size, 'cache-control': 'no-store' });
    const stream = createReadStream(file[0]);
    if (req.url === '/assets/ctc/model_uint8.onnx' && corruptModel) {
      let first = true;
      stream.pipe(new Transform({ transform(chunk, _encoding, callback) {
        if (first) { chunk[0] ^= 1; first = false; }
        callback(null, chunk);
      } })).pipe(res);
    } else stream.pipe(res);
  }
  catch { res.writeHead(500); res.end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
let browser;
try {
  browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const result = await page.evaluate(async () => {
    const { CtcInference } = await import('/ctc-inference.js');
    const samples = new Float32Array(await (await fetch('/input.f32')).arrayBuffer());
    const expected = new Float32Array(await (await fetch('/expected.f32')).arrayBuffer());
    const firstSample = samples[0];
    const client = new CtcInference();
    try {
      const result = await client.infer(samples);
      const again = await client.infer(samples);
      let maxDifference = 0;
      for (let i = 0; i < expected.length; i++) maxDifference = Math.max(maxDifference,
        Math.abs(expected[i] - result.scores[i]), Math.abs(expected[i] - again.scores[i]));
      return { frames: result.frames, vocab: result.vocab, length: result.scores.length,
        maxDifference, callerSamplesIntact: samples[0] === firstSample && samples.length === 35840 };
    } finally { client.close(); }
  });
  assert.equal(result.frames, 111);
  assert.equal(result.vocab, 32);
  assert.equal(result.length, 111 * 32);
  assert.ok(result.maxDifference < 1e-5, `retained WASM logits differ by ${result.maxDifference}`);
  assert.equal(result.callerSamplesIntact, true);
  corruptModel = true;
  const corrupt = await page.evaluate(async () => {
    const { CtcInference } = await import('/ctc-inference.js');
    const client = new CtcInference();
    try { await client.infer(new Float32Array(400)); return 'unexpected success'; }
    catch (error) { return error.message; }
    finally { client.close(); }
  });
  assert.match(corrupt, /checksum mismatch/);
  console.log('Browser CTC worker: real model, logits, ownership and corrupt-model rejection passed');
} finally {
  if (browser) await browser.close();
  await new Promise(resolve => server.close(resolve));
}
