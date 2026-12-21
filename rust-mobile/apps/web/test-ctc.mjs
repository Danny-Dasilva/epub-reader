// Exercise the actual wasm-bindgen decoder on retained browser CTC logits.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const evidence = join(root, '../../benchmarks/results/web-ctc-compatibility-2026-11-08');
const raw = await readFile(join(evidence, 'browser-logits.f32'));
const logits = Array.from({ length: raw.length / 4 }, (_, i) => raw.readFloatLE(i * 4));
const vocab = JSON.parse(await readFile(join(root, '../../models/wav2vec2-ctc/vocab.json')));
const expected = JSON.parse(await readFile(join(evidence, 'ctc-comparison.json'))).browser_frames;
const words = ['THE', 'LIGHTHOUSE', 'SHINES', 'BRIGHTLY'];
const tokens = [], spans = [];
for (const word of words) {
  if (tokens.length) tokens.push(vocab['|']);
  const start = tokens.length;
  for (const character of word) tokens.push(vocab[character]);
  spans.push([start, tokens.length]);
}
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.route('https://ctc.test/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/') return route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html><title>CTC test</title>' });
    if (!['/pkg/reader_web.js', '/pkg/reader_web_bg.wasm'].includes(path)) return route.abort();
    return route.fulfill({ status: 200, contentType: path.endsWith('.wasm') ? 'application/wasm' : 'text/javascript', body: await readFile(join(root, path)) });
  });
  await page.goto('https://ctc.test/');
  const result = await page.evaluate(async ({ logits, tokens, spans }) => {
    const module = await import('/pkg/reader_web.js');
    await module.default('/pkg/reader_web_bg.wasm');
    const decoded = JSON.parse(module.ctc_align_json(new Float32Array(logits), 32, new Uint32Array(tokens), 0));
    let invalidRejected = false;
    try { module.ctc_align_json(new Float32Array([0, 1]), 32, new Uint32Array([1]), 0); }
    catch { invalidRejected = true; }
    return { words: spans.map(([start, end]) => [decoded[start][0], decoded[end - 1][1]]), invalidRejected };
  }, { logits, tokens, spans });
  assert.deepEqual(result.words, expected);
  assert.equal(result.invalidRejected, true);
  console.log('Browser WASM CTC decoder: retained-logit parity and invalid-shape rejection passed');
} finally { await browser.close(); }
