// End-to-end browser alignment experiment on retained 24 kHz PCM.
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
  ['/ctc-inference.js', [resolve(root, 'ctc-inference.js'), 'text/javascript']],
  ['/ctc-inference.worker.js', [resolve(root, 'ctc-inference.worker.js'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort.min.mjs', [resolve(dist, 'ort.min.mjs'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.mjs', [resolve(dist, 'ort-wasm-simd-threaded.jsep.mjs'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.wasm', [resolve(dist, 'ort-wasm-simd-threaded.jsep.wasm'), 'application/wasm']],
  ['/assets/ctc/model_uint8.onnx', [resolve(root, '../../models/wav2vec2-ctc/model_uint8.onnx'), 'application/octet-stream']],
  ['/vocab.json', [resolve(root, '../../models/wav2vec2-ctc/vocab.json'), 'application/json']],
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
    const { CtcInference } = await import('/ctc-inference.js');
    const vocab = await (await fetch('/vocab.json')).json();
    const pcm = new Float32Array(await (await fetch('/pcm.f32')).arrayBuffer());
    const words = JSON.parse(core.phonon_transcript_json(text));
    const tokens = [], spans = [];
    for (const word of words) {
      if (tokens.length) tokens.push(vocab['|']);
      const start = tokens.length;
      for (const character of word.spoken.toUpperCase()) {
        if (!Number.isInteger(vocab[character])) throw new Error('unsupported CTC character');
        tokens.push(vocab[character]);
      }
      spans.push([start, tokens.length]);
    }
    const client = new CtcInference();
    try {
      const { scores, vocab: size } = await client.infer(core.ctc_preprocess_24khz(pcm));
      const decoded = JSON.parse(core.ctc_align_json(scores, size, new Uint32Array(tokens), vocab['<pad>']));
      return spans.map(([start, end], index) => ({ source: words[index].source,
        samples: [decoded[start][0] * 480, Math.min(pcm.length, decoded[end - 1][1] * 480)] }));
    } finally { client.close(); }
  }, reference.text);
  assert.equal(result.length, reference.ranges.length);
  let lastEnd = 0;
  for (let i = 0; i < result.length; i++) {
    assert.deepEqual(result[i].source, reference.ranges[i].source);
    assert.ok(result[i].samples[0] >= lastEnd && result[i].samples[0] < result[i].samples[1]);
    assert.ok(result[i].samples[1] <= reference.samples);
    lastEnd = result[i].samples[1];
  }
  const maxDelta = Math.max(...result.flatMap((word, i) => word.samples.map((value, j) => Math.abs(value - reference.ranges[i].samples[j]))));
  console.log(JSON.stringify({ words: result, native: reference.ranges, maxBoundaryDifferenceSamples: maxDelta }));
} finally {
  if (browser) await browser.close();
  await new Promise(resolve => server.close(resolve));
}
