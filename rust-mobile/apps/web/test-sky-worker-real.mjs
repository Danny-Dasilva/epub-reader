// Real browser worker, phonemizer and Sky graphs; no audio output is used.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const root = dirname(fileURLToPath(import.meta.url));
const server = createServer(async (request, response) => {
  const name = new URL(request.url, 'http://127.0.0.1').pathname.slice(1);
  if (name === 'probe') { response.writeHead(200, { 'content-type': 'text/html' }).end('<title>Sky probe</title>'); return; }
  if (name.includes('..')) { response.writeHead(404).end(); return; }
  const file = resolve(root, name);
  try {
    const size = (await stat(file)).size;
    const type = name.endsWith('.wasm') ? 'application/wasm' : /\.(?:mjs|js)$/.test(name) ? 'text/javascript' : 'application/octet-stream';
    response.writeHead(200, { 'content-type': type, 'content-length': size }); createReadStream(file).pipe(response);
  } catch { response.writeHead(404).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/probe`);
  const result = await page.evaluate(async () => {
    const { SkyClient } = await import('/sky-client.js');
    const controller = new AbortController(), phases = [];
    const client = new SkyClient({ onProgress: progress => phases.push(progress.phase) });
    try {
      const chunks = [];
      for await (const pcm of client.stream('The ocean rolls gently.', { signal: controller.signal })) chunks.push(pcm);
      if (chunks.length !== 1) throw new Error(`Expected one chunk, got ${chunks.length}`);
      const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', chunks[0].buffer));
      const multi = [];
      for await (const pcm of client.stream('Hello. Goodbye.', { signal: controller.signal })) multi.push(pcm);
      return { samples: chunks[0].length, hash: [...bytes].map(x => x.toString(16).padStart(2,'0')).join(''), phases,
        finite: chunks[0].every(Number.isFinite), multiChunks: multi.length,
        pause: multi[1]?.subarray(0, 5280).every(value => value === 0), secondHasAudio: multi[1]?.subarray(5280).some(value => value !== 0) };
    } finally { client.close(); }
  });
  assert.equal(result.samples, 51456);
  assert.equal(result.hash, '47b17e4793e84963aed7900368a1e9d085eeeb579fae4dbf3d78bdb8d4c1ceeb');
  assert.equal(result.finite, true);
  assert.equal(result.multiChunks, 2);
  assert.equal(result.pause, true);
  assert.equal(result.secondHasAudio, true);
  assert.ok(result.phases.includes('loading') && result.phases.includes('synthesizing'));
  const faster = await page.evaluate(async () => {
    const { SkyClient } = await import('/sky-client.js');
    const client = new SkyClient({ speedPercent: 150 });
    try {
      const chunks = [];
      for await (const pcm of client.stream('The ocean rolls gently.', { signal: new AbortController().signal })) chunks.push(pcm);
      if (chunks.length !== 1) throw new Error('Expected one Sky chunk');
      const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', chunks[0].buffer));
      return { samples: chunks[0].length, hash: [...bytes].map(x => x.toString(16).padStart(2,'0')).join('') };
    } finally { client.close(); }
  });
  assert.equal(faster.samples, 37632);
  assert.equal(faster.hash, '28d10252905d1d5b88aafd397a3d5495168bff66d0ceb9326a80173797c8097a');
  const legacy = await page.evaluate(() => new Promise((resolve, reject) => {
    const worker = new Worker('/sky.worker.js', { type: 'module' });
    worker.onerror = error => { worker.terminate(); reject(new Error(error.message)); };
    worker.onmessage = ({ data }) => {
      worker.terminate();
      if (data.error) reject(new Error(data.error)); else resolve(data.pcm.length);
    };
    worker.postMessage({ id: 1, text: 'The ocean rolls gently.', stream: true });
  }));
  assert.equal(legacy, 51456, 'an older open client must retain the 1.05× default');
  await page.route('**/vendor/sky/**', route => route.abort());
  const failure = await page.evaluate(async () => {
    const { SkyClient } = await import('/sky-client.js');
    const client = new SkyClient();
    try {
      const iterator = client.stream('Hello.', { signal: new AbortController().signal })[Symbol.asyncIterator]();
      await iterator.next();
      return '';
    } catch (error) { return String(error.message); }
    finally { client.close(); }
  });
  assert.ok(failure, 'missing Sky assets must reject the request');
  console.log(JSON.stringify({ ...result, faster }));
} finally { await browser.close(); await new Promise(resolve => server.close(resolve)); }
