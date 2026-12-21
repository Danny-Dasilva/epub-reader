// Real browser eSpeak/WASM + model, with a fake output device. No listening.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const previous = process.env.LEOKANI_PREVIOUS_FRONTEND;
const previousVersion = Number(process.env.LEOKANI_PREVIOUS_VERSION ?? 9);
const server = createServer(async (request, response) => {
  const url = new URL(request.url, 'http://localhost');
  const file = url.pathname === '/' ? 'index.html' : decodeURIComponent(url.pathname.slice(1));
  if (file.includes('..')) return response.writeHead(400).end();
  const version = /^\?v=(\d+)$/.exec(url.search);
  if (previous && file === 'vendor/leokani/frontend.mjs' && version && Number(version[1]) > previousVersion) return response.writeHead(404).end();
  try {
    const body = await readFile(previous && file === 'vendor/leokani/frontend.mjs' && version && Number(version[1]) === previousVersion ? previous : join(root, file));
    const type = file.endsWith('.wasm') ? 'application/wasm' : /\.(m?js)$/.test(file) ? 'text/javascript' : file.endsWith('.json') ? 'application/json' : 'text/html';
    response.writeHead(200, { 'content-type': type }).end(body);
  } catch { response.writeHead(404).end(); }
});
await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
let browser;
try {
  browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const inputs = ['On the table.', 'On the ocean.', 'The cat sat on the mat.', 'The old house—empty for years—stood on the hill.'];
  const rows = await page.evaluate(async inputs => {
    const worker = new Worker('./leokani.worker.js', { type: 'module' });
    const encoder = new TextEncoder();
    const result = [];
    try {
      for (const [index, text] of inputs.entries()) {
        const message = await new Promise((resolve, reject) => {
          worker.onerror = event => reject(new Error(event.message));
          worker.onmessage = ({ data }) => data.error ? reject(new Error(data.error)) : resolve(data);
          worker.postMessage({ id: index + 1, text, aligned: true });
        });
        const pcm = new Uint8Array(message.pcm.buffer, message.pcm.byteOffset, message.pcm.byteLength);
        const digest = [...new Uint8Array(await crypto.subtle.digest('SHA-256', pcm))].map(x => x.toString(16).padStart(2, '0')).join('');
        const source = encoder.encode(text), decoder = new TextDecoder('utf-8', { fatal: true });
        result.push({ text, digest, frames: message.pcm.length, warning: message.timing.warning,
          words: message.timing.ranges?.map(r => decoder.decode(source.slice(r.sourceStart, r.sourceEnd))) ?? [] });
      }
      return result;
    } finally { worker.terminate(); }
  }, inputs);
  if (!previous) {
    for (const [i, expected] of [
      ['On', 'the', 'table'], ['On', 'the', 'ocean'], ['The', 'cat', 'sat', 'on', 'the', 'mat'],
      ['The', 'old', 'house', 'empty', 'for', 'years', 'stood', 'on', 'the', 'hill'],
    ].entries()) {
      assert.equal(rows[i].warning, null, rows[i].text);
      assert.deepEqual(rows[i].words, expected, rows[i].text);
    }
  }
  console.log(JSON.stringify(rows, null, 2));
} finally { await browser?.close(); await new Promise(resolve => server.close(resolve)); }
