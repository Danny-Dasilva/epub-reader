// Measures the actual local Leokani worker, not audible output or Android.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import os from 'node:os';

const root = join(dirname(fileURLToPath(import.meta.url)), '../apps/web');
const input = process.env.BENCH_TTS_TEXT || 'The lighthouse shines brightly.';
const trials = Number(process.env.BENCH_TRIALS || 3);
if (!Number.isInteger(trials) || trials < 1 || trials > 20) throw Error('BENCH_TRIALS must be an integer from 1 to 20');
const server = createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url, 'http://localhost').pathname);
  if (path === '/__bench') return res.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html>');
  if (path.includes('..')) return res.writeHead(400).end();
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
  const results = [];
  for (let trial = 0; trial < trials; trial++) {
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}/__bench`);
    const run = await page.evaluate(async text => {
      const started = performance.now();
      const worker = new Worker('./leokani.worker.js', { type: 'module' });
      let id = 0;
      async function synthesize() {
        const request = ++id;
        const before = performance.now();
        const data = await new Promise((resolve, reject) => {
          worker.onmessage = ({ data }) => data.id === request && (data.error ? reject(Error(data.error)) : resolve(data));
          worker.onerror = event => reject(Error(event.message));
          worker.postMessage({ id: request, text });
        });
        const elapsedMs = performance.now() - before;
        if (!(data.pcm instanceof Float32Array) || !data.pcm.length || !data.pcm.every(Number.isFinite)) throw Error('invalid PCM');
        return { elapsedMs, samples: data.pcm.length, audioSeconds: data.pcm.length / 24000 };
      }
      try {
        const first = await synthesize();
        const firstFromWorkerCreationMs = performance.now() - started;
        return { first, firstFromWorkerCreationMs, warm: [await synthesize(), await synthesize()] };
      } finally { worker.terminate(); }
    }, input);
    results.push(run);
    await context.close();
  }
  console.log(JSON.stringify({ input, sampleRate: 24000, browser: browser.version(), host: { platform: os.platform(), release: os.release(), arch: os.arch(), cpu: os.cpus()[0]?.model }, notes: ['Cold worker includes module, model and frontend loading.', 'Fresh browser context per trial; browser, OS and file caches may be warm.', 'Worker message delivery is included; no audio device, listening, or Android measurement.'], trials: results }, null, 2));
} finally {
  if (browser) await browser.close();
  await new Promise(resolve => server.close(resolve));
}
