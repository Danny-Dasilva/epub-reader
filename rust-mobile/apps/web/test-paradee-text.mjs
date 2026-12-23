// Real Paradee worker: text outside its dictionaries and alphabet is still read.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const server = createServer(async (request, response) => {
  const name = new URL(request.url, 'http://127.0.0.1').pathname.slice(1);
  if (name.includes('..')) { response.writeHead(404).end(); return; }
  if (!name) { response.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html>'); return; }
  const type = name.endsWith('.wasm') ? 'application/wasm' : /\.(?:mjs|js)$/.test(name) ? 'text/javascript' : 'application/octet-stream';
  try { response.writeHead(200, { 'content-type': type }).end(await readFile(resolve(root, name))); }
  catch { response.writeHead(404).end(); }
});
await new Promise(ready => server.listen(0, '127.0.0.1', ready));
const browser = await chromium.launch({ ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const texts = ['The quick brown fox.', '‘’Tis the runnin’ dogs’ bowl,’ he said.', 'It cost £3.50 + 5% at 9:05 → £4 ★.',
    'Dvořák met Łukasz [sic] in Москва.', '☞ ❦', `A${'h'.repeat(75)}!`];
  const seconds = await page.evaluate(async texts => {
    const worker = new Worker('./paradee.worker.js', { type: 'module' });
    const ask = message => new Promise((done, fail) => {
      worker.onmessage = ({ data }) => data.error ? fail(new Error(data.error)) : done(data);
      worker.postMessage(message);
    });
    const result = [];
    for (const [id, text] of texts.entries()) {
      let samples = 0;
      for (let part = await ask({ id, text, speedPercent: 100, stream: true }); !part.done; part = await ask({ id, next: true, speedPercent: 100 })) {
        samples += part.pcm.length;
      }
      result.push(samples / 24_000);
    }
    return result;
  }, texts);
  console.log(texts.map((text, index) => `${seconds[index].toFixed(2)}s ${text}`).join('\n'));
  assert.ok(seconds.every((value, index) => index === 4 ? value > 0 && value < 0.5 : value > 0.7));
} finally { await browser.close(); await new Promise(done => server.close(done)); }
