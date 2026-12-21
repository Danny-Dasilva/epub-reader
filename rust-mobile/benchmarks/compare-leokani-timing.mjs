// Compare browser model-duration ranges with native reference output.
// Agreement is structural parity, not acoustic word-boundary validation.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const [inputFile, nativeFile, outputFile] = process.argv.slice(2);
if (!inputFile || !nativeFile || !outputFile) throw Error('usage: node compare-leokani-timing.mjs INPUT_JSON NATIVE_JSON OUTPUT_JSON');
const input = JSON.parse(await readFile(inputFile));
const native = JSON.parse(await readFile(nativeFile));
if (!Array.isArray(input) || input.length !== native.length) throw Error('input/reference count mismatch');
const root = join(dirname(fileURLToPath(import.meta.url)), '../apps/web');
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
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/__bench`);
  const rows = await page.evaluate(async texts => {
    const worker = new Worker('./leokani.worker.js', { type: 'module' });
    try {
      const rows = [];
      for (let i = 0; i < texts.length; i++) {
        const reply = await new Promise((resolve, reject) => {
          worker.onmessage = ({ data }) => data.id === i + 1 && (data.error ? reject(Error(data.error)) : resolve(data));
          worker.onerror = event => reject(Error(event.message));
          worker.postMessage({ id: i + 1, text: texts[i], aligned: true });
        });
        if (!(reply.pcm instanceof Float32Array) || !reply.pcm.length || !reply.pcm.every(Number.isFinite)) throw Error('invalid PCM');
        rows.push({ text: texts[i], samples: reply.pcm.length, timing: reply.timing });
      }
      return rows;
    } finally { worker.terminate(); }
  }, input);
  const equalRanges = (a, b) => {
    if (!a?.length || !b?.length) return !a?.length && !b?.length;
    const fields = ['sourceStart', 'sourceEnd', 'startFrame', 'endFrame'];
    return a.length === b.length && a.every((range, i) => fields.every(field => range[field] === b[i][field]));
  };
  const comparisons = rows.map((browser, i) => ({ browser, native: native[i], sameText: browser.text === native[i].text, sameSamples: browser.samples === native[i].samples, sameRanges: equalRanges(browser.timing?.ranges, native[i].ranges) }));
  await writeFile(outputFile, JSON.stringify({ browser: browser.version(), comparisons }, null, 2));
  console.log(`Recorded ${comparisons.length} native/browser timing comparisons`);
} finally {
  if (browser) await browser.close();
  await new Promise(resolve => server.close(resolve));
}
