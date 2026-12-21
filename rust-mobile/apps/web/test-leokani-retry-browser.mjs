// Exercise adaptive retry and already-delivered audio without real model cost.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const server = createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url, 'http://localhost').pathname);
  if (path === '/__test') return res.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html>');
  const mocks = {
    '/vendor/leokani/espeak-probe.mjs': 'export default async function(){ return {}; }',
    '/vendor/leokani/frontend.mjs': 'export function createFrontend(){ return text => ({phonemes:text, provenance:null, provenanceComplete:false}); }',
    '/vendor/leokani/config.json': JSON.stringify({ sample_rate: 24000, vocab: { a: 1, b: 2, ' ': 3 } }),
    '/vendor/leokani/ort.wasm.bundle.min.mjs': `export const env={wasm:{}};
      export class Tensor { constructor(_type,data,dims){this.data=data;this.dims=dims;} }
      export const InferenceSession={async create(){return {outputNames:['mag','phase'],async run({ids}){
        const length=ids.data.length, kind=Number(ids.data[1]); postMessage({trace:{length,kind}});
        const frames=kind===2 && length>102 ? 1701 : 1;
        const dims=[1,513,frames], duration=new BigInt64Array(length); duration[0]=BigInt(frames);
        return {mag:{dims,data:new Float32Array(513*frames)},phase:{dims,data:new Float32Array(513*frames)},'/Mul_18_output_0':{data:duration}};
      }}}};`,
  };
  if (Object.hasOwn(mocks, path)) return res.writeHead(200, { 'content-type': path.endsWith('.json') ? 'application/json' : 'text/javascript' }).end(mocks[path]);
  if (path.includes('..')) return res.writeHead(400).end();
  try { const body = await readFile(join(root, path.slice(1))); return res.writeHead(200, { 'content-type': 'text/javascript' }).end(body); }
  catch { return res.writeHead(404).end(); }
});
await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
let browser;
try {
  browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/__test`);
  const result = await page.evaluate(async () => {
    const worker = new Worker('./leokani.worker.js', { type: 'module' });
    const traces = [], chunks = [];
    try {
      return await new Promise((resolve, reject) => {
        worker.onerror = event => reject(Error(event.message));
        worker.onmessage = ({ data }) => {
          if (data.trace) { traces.push(data.trace); return; }
          if (data.error) return reject(Error(data.error));
          if (data.done) return resolve({ traces, chunks });
          chunks.push({ samples: data.pcm.length, warning: data.timing?.warning });
          worker.postMessage({ id: 1, next: true });
        };
        worker.postMessage({ id: 1, text: 'a '.repeat(200) + 'b '.repeat(100), aligned: true, stream: true });
      });
    } finally { worker.terminate(); }
  });
  assert.equal(result.chunks.length, 3);
  assert.ok(result.chunks.every(chunk => chunk.samples === 300 && /unavailable/i.test(chunk.warning)));
  assert.equal(result.traces.filter(trace => trace.kind === 1).length, 1, 'already-delivered first chunk must never be replayed');
  assert.ok(result.traces.filter(trace => trace.kind === 2).length >= 3, 'oversized second chunk should be retried and split');
  console.log(JSON.stringify(result));
} finally { if (browser) await browser.close(); await new Promise(resolve => server.close(resolve)); }
