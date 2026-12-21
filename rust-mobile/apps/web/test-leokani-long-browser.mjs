// Real Leokani/eSpeak browser inference; no audible output or acoustic labels.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const server = createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url, 'http://localhost').pathname);
  if (path.includes('..')) return res.writeHead(400).end();
  if (path === '/__test') return res.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html>');
  try {
    const data = await readFile(join(root, path.slice(1)));
    const type = path.endsWith('.wasm') ? 'application/wasm' : /\.(m?js)$/.test(path) ? 'text/javascript' : path.endsWith('.json') ? 'application/json' : 'application/octet-stream';
    res.writeHead(200, { 'content-type': type }).end(data);
  } catch { res.writeHead(404).end(); }
});
await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
let browser;
try {
  browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/__test`);
  const result = await page.evaluate(async () => {
    const { default: espeak } = await import('./vendor/leokani/espeak-probe.mjs');
    const { createFrontend } = await import('./vendor/leokani/frontend.mjs');
    const text = 'lighthouse '.repeat(60).trim() + '.';
    const front = createFrontend(await espeak());
    const value = front(text, { recoverPartial: true });
    const tokenCount = [...new Intl.Segmenter('en', { granularity: 'grapheme' }).segment(value.phonemes)].length;
    const worker = new Worker('./leokani.worker.js', { type: 'module' });
    try {
      const data = await new Promise((resolve, reject) => {
        worker.onmessage = ({ data }) => data.error ? reject(Error(data.error)) : resolve(data);
        worker.onerror = event => reject(Error(event.message));
        worker.postMessage({ id: 1, text, aligned: true });
      });
      return { tokenCount, sampleCount: data.pcm.length, finite: data.pcm.every(Number.isFinite), timing: data.timing };
    } finally { worker.terminate(); }
  });
  assert.ok(result.tokenCount > 400, `expected a long phrase, got ${result.tokenCount} tokens`);
  assert.ok(result.sampleCount > 0 && result.sampleCount <= 1440000 && result.finite);
  assert.equal(result.timing.warning, null);
  assert.equal(result.timing.ranges.length, 60);
  let previous = 0;
  for (let i = 0; i < result.timing.ranges.length; i++) {
    const word = result.timing.ranges[i];
    assert.deepEqual([word.sourceStart, word.sourceEnd], [i * 11, i * 11 + 10]);
    assert.ok(word.startFrame >= previous && word.endFrame > word.startFrame && word.endFrame <= result.sampleCount);
    previous = word.endFrame;
  }
  assert.ok(result.timing.ranges.at(-1).startFrame > 480000, 'later chunk timing must use the combined PCM offset');
  const cancelled = await page.evaluate(async () => {
    const { LeokaniClient } = await import('./leokani-client.js');
    const client = new LeokaniClient(), signal = new AbortController().signal;
    await client.request('A short sentence.', signal);
    const pending = client.request('lighthouse '.repeat(60).trim() + '.', signal, true);
    await new Promise(resolve => setTimeout(resolve, 25));
    client.close();
    try { await pending; return false; }
    catch (error) { return error.name === 'AbortError'; }
  });
  assert.equal(cancelled, true, 'closing a warm worker cancels an outstanding long request');
  const cancelledStream = await page.evaluate(async () => {
    const { LeokaniClient } = await import('./leokani-client.js');
    const client = new LeokaniClient(), controller = new AbortController();
    const stream = client.streamAligned('lighthouse '.repeat(60).trim() + '.', { signal: controller.signal });
    const iterator = stream[Symbol.asyncIterator]();
    try {
      const first = await iterator.next();
      if (first.done || !first.value.pcm.length) return false;
      const next = iterator.next();
      stream.cancel();
      try { await next; return false; }
      catch (error) { return error.name === 'AbortError'; }
    } finally { client.close(); }
  });
  assert.equal(cancelledStream, true, 'cancelling after one streamed chunk rejects the pending next chunk');
  // Exercise the actual playback API rather than only the diagnostic
  // single-response API: chunks are pulled one at a time with local timings.
  const streamed = await page.evaluate(async () => {
    const { LeokaniClient } = await import('./leokani-client.js');
    const client = new LeokaniClient(), controller = new AbortController();
    const stream = client.streamAligned('lighthouse '.repeat(60).trim() + '.', { signal: controller.signal });
    let samples = 0, chunks = 0, firstMs = 0;
    const ranges = [], start = performance.now();
    try {
      for await (const part of stream) {
        if (!chunks) firstMs = performance.now() - start;
        if (!(part.pcm instanceof Float32Array) || !part.pcm.length || !part.pcm.every(Number.isFinite)) throw Error('invalid PCM');
        for (const range of part.timing?.ranges ?? []) ranges.push({ ...range, startFrame: range.startFrame + samples, endFrame: range.endFrame + samples });
        samples += part.pcm.length;
        chunks++;
      }
      return { chunks, samples, ranges, firstMs, totalMs: performance.now() - start };
    } finally { client.close(); }
  });
  assert.ok(streamed.chunks > 1 && streamed.samples > 480000 && streamed.samples <= 1440000);
  assert.equal(streamed.ranges.length, 60);
  for (let i = 0; i < streamed.ranges.length; i++) {
    const range = streamed.ranges[i];
    assert.deepEqual([range.sourceStart, range.sourceEnd], [i * 11, i * 11 + 10]);
    assert.ok(range.endFrame <= streamed.samples && range.endFrame > range.startFrame);
    if (i) assert.ok(range.startFrame >= streamed.ranges[i - 1].endFrame);
  }
  const passage = await readFile(join(root, '../../benchmarks/results/parity-ux-audit-2026-11-17/leokani-decoder-passage.txt'), 'utf8');
  const oversized = await page.evaluate(async text => {
    const { LeokaniClient } = await import('./leokani-client.js');
    const client = new LeokaniClient(), signal = new AbortController().signal;
    let samples = 0, chunks = 0, words = 0, last = null;
    try {
      for await (const { pcm, timing } of client.streamAligned(text, { signal })) {
        if (!(pcm instanceof Float32Array) || !pcm.length || pcm.length > 480000 || !pcm.every(Number.isFinite)) {
          throw Error('invalid streamed PCM');
        }
        if (timing?.warning) throw Error(timing.warning);
        for (const word of timing?.ranges ?? []) {
          const current = { ...word, startFrame: word.startFrame + samples, endFrame: word.endFrame + samples };
          if (current.sourceEnd <= current.sourceStart || current.endFrame <= current.startFrame ||
              current.endFrame > samples + pcm.length ||
              (last && (current.startFrame < last.endFrame || current.sourceStart < last.sourceStart))) {
            throw Error('invalid streamed word range');
          }
          last = current;
          words++;
        }
        samples += pcm.length;
        chunks++;
      }
      let collectedError;
      try { await client.request(text, signal, true); }
      catch (error) { collectedError = error.message; }
      return { samples, chunks, words, last, collectedError };
    } finally { client.close(); }
  }, passage);
  assert.ok(oversized.samples > 1440000, 'playback must stream more than a minute of generated audio');
  assert.ok(oversized.chunks > 16, `expected adaptive streaming beyond sixteen chunks, got ${oversized.chunks}`);
  assert.equal(oversized.words, 672);
  assert.equal(passage.slice(oversized.last.sourceStart, oversized.last.sourceEnd), 'table');
  assert.match(oversized.collectedError, /60-second audio limit|chunk limit/);
  // An unsupported expression makes this long passage incomplete. Long
  // chunking must preserve the generated audio while withholding timing.
  const incomplete = await page.evaluate(async () => {
    const { default: espeak } = await import('./vendor/leokani/espeak-probe.mjs');
    const { createFrontend } = await import('./vendor/leokani/frontend.mjs');
    const text = 'The moon rose above the quiet valley. '.repeat(14) + 'Bad −5°C then good words.';
    const front = createFrontend(await espeak());
    const value = front(text, { recoverPartial: true });
    const tokenCount = [...new Intl.Segmenter('en', { granularity: 'grapheme' }).segment(value.phonemes)].length;
    const worker = new Worker('./leokani.worker.js', { type: 'module' });
    try {
      const data = await new Promise((resolve, reject) => {
        worker.onmessage = ({ data }) => data.error ? reject(Error(data.error)) : resolve(data);
        worker.onerror = event => reject(Error(event.message));
        worker.postMessage({ id: 1, text, aligned: true });
      });
      return { tokenCount, complete: value.provenanceComplete, samples: data.pcm.length, timing: data.timing };
    } finally { worker.terminate(); }
  });
  assert.ok(incomplete.tokenCount > 400 && !incomplete.complete && incomplete.samples > 0,
    JSON.stringify({ tokenCount: incomplete.tokenCount, complete: incomplete.complete, samples: incomplete.samples }));
  assert.equal(incomplete.timing.ranges, null);
  assert.match(incomplete.timing.warning, /unavailable/i);
  console.log(JSON.stringify({ ...result, timing: { count: result.timing.ranges?.length ?? 0, warning: result.timing.warning },
    streaming: { chunks: streamed.chunks, samples: streamed.samples, ranges: streamed.ranges.length, firstMs: streamed.firstMs, totalMs: streamed.totalMs },
    oversized }));
} finally {
  if (browser) await browser.close();
  await new Promise(resolve => server.close(resolve));
}
