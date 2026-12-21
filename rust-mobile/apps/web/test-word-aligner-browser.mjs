// Real-model, isolated browser test; no claim of acoustic timing accuracy.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { readFile, stat } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const repo = resolve(root, '../../..');
const dist = resolve(repo, 'node_modules/onnxruntime-web/dist');
const fixtures = resolve(root, '../../crates/reader-web/tests/fixtures');
const reference = JSON.parse(await readFile(resolve(fixtures, 'phonon-native-alignment.json')));
const files = new Map([
  ['/pkg/reader_web.js', [resolve(root, 'pkg/reader_web.js'), 'text/javascript']],
  ['/pkg/reader_web_bg.wasm', [resolve(root, 'pkg/reader_web_bg.wasm'), 'application/wasm']],
  ['/word-aligner.js', [resolve(root, 'word-aligner.js'), 'text/javascript']],
  ['/ctc-inference.js', [resolve(root, 'ctc-inference.js'), 'text/javascript']],
  ['/ctc-inference.worker.js', [resolve(root, 'ctc-inference.worker.js'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort.min.mjs', [resolve(dist, 'ort.min.mjs'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.mjs', [resolve(dist, 'ort-wasm-simd-threaded.jsep.mjs'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.wasm', [resolve(dist, 'ort-wasm-simd-threaded.jsep.wasm'), 'application/wasm']],
  ['/assets/ctc/model_uint8.onnx', [resolve(root, '../../models/wav2vec2-ctc/model_uint8.onnx'), 'application/octet-stream']],
  ['/pcm.f32', [resolve(fixtures, 'phonon-24khz.f32'), 'application/octet-stream']],
]);
const server = createServer(async (req, res) => {
  if (req.url === '/') { res.writeHead(200, { 'content-type': 'text/html' }); res.end('<!doctype html>'); return; }
  const file = files.get(req.url);
  if (!file) { res.writeHead(404); res.end(); return; }
  try { const size = (await stat(file[0])).size; res.writeHead(200, { 'content-type': file[1], 'content-length': size }); createReadStream(file[0]).pipe(res); }
  catch { res.writeHead(500); res.end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
let browser;
try {
  browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const result = await page.evaluate(async text => {
    const core = await import('/pkg/reader_web.js');
    await core.default('/pkg/reader_web_bg.wasm');
    const { WordAligner } = await import('/word-aligner.js');
    const aligner = new WordAligner({ core });
    try {
      const pcm = new Float32Array(await (await fetch('/pcm.f32')).arrayBuffer());
      return await aligner.align(text, pcm);
    } finally { aligner.close(); }
  }, reference.text);
  assert.equal(result.length, reference.ranges.length);
  let lastEnd = 0, maxDelta = 0;
  for (let i = 0; i < result.length; i++) {
    const word = result[i], expected = reference.ranges[i];
    assert.deepEqual([word.sourceStart, word.sourceEnd], expected.source);
    assert.ok(word.startFrame >= lastEnd && word.startFrame < word.endFrame && word.endFrame <= reference.samples);
    lastEnd = word.endFrame;
    maxDelta = Math.max(maxDelta, Math.abs(word.startFrame - expected.samples[0]), Math.abs(word.endFrame - expected.samples[1]));
  }
  console.log(JSON.stringify({ wordCount: result.length, maxDifferenceFromNativeSamples: maxDelta, result }));
} finally {
  if (browser) await browser.close();
  await new Promise(resolve => server.close(resolve));
}
