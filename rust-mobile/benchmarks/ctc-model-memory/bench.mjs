// Isolated host experiment: releasing the verified source buffer after ORT
// session construction. Does not change the production worker.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { readFile, stat, mkdir, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { resolve, join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const app = resolve(root, 'apps/web');
const output = process.argv[2] && resolve(process.argv[2]);
if (!output) throw new Error('usage: node bench.mjs NEW_OUTPUT_DIR');
await mkdir(output);
const original = await readFile(join(app, 'ctc-inference.worker.js'), 'utf8');
const needle = "session = await ort.InferenceSession.create(model, { executionProviders: ['wasm'] });";
if (original.split(needle).length !== 2) throw new Error('unexpected worker source');
const candidate = original.replace(needle, `${needle}\n        if (typeof model.buffer.transfer === 'function') model.buffer.transfer(0);`);
let variant = 'baseline';
const allowed = new Map([
  ['/ctc-inference.js', [join(app, 'ctc-inference.js'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort.min.mjs', [join(app, 'vendor/onnxruntime-web/ort.min.mjs'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.mjs', [join(app, 'vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.mjs'), 'text/javascript']],
  ['/vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.wasm', [join(app, 'vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.wasm'), 'application/wasm']],
  ['/assets/ctc/model_uint8.onnx', [join(app, 'assets/ctc/model_uint8.onnx'), 'application/octet-stream']],
  ['/input.f32', [join(root, 'benchmarks/results/web-ctc-compatibility-2026-11-08/input.f32'), 'application/octet-stream']],
]);
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
const hashes = {};
for (const [path, [file]] of allowed) hashes[path] = hash(await readFile(file));
hashes.baselineWorker = hash(original); hashes.candidateWorker = hash(candidate);
await writeFile(join(output, 'hashes.json'), JSON.stringify(hashes, null, 2));
const server = createServer(async (req, res) => {
  if (req.url === '/') { res.writeHead(200, {'content-type':'text/html'}).end('<!doctype html>'); return; }
  if (req.url === '/ctc-inference.worker.js') { res.writeHead(200, {'content-type':'text/javascript', 'cache-control':'no-store'}).end(variant === 'baseline' ? original : candidate); return; }
  const file = allowed.get(req.url);
  if (!file) { res.writeHead(404).end(); return; }
  try { const size=(await stat(file[0])).size; res.writeHead(200, {'content-type':file[1], 'content-length':size, 'cache-control':'no-store'}); createReadStream(file[0]).pipe(res); }
  catch { res.writeHead(500).end(); }
});
await new Promise(done => server.listen(0,'127.0.0.1',done));
async function snapshot(session) {
  const processes = (await session.send('SystemInfo.getProcessInfo')).processInfo;
  const values = await Promise.all(processes.map(async process => {
    try { const content = await readFile(`/proc/${process.id}/smaps_rollup`, 'utf8');
      const match = content.match(/^Pss:\s+(\d+) kB/m); return match ? Number(match[1]) : null;
    } catch { return null; }
  }));
  return { at: Date.now(), processes: values.length, pssKb: values.every(value => value !== null) ? values.reduce((a,b) => a+b,0) : null };
}
const order = ['baseline', 'transfer', 'transfer', 'baseline', 'baseline', 'transfer'];
const results = [];
try {
  for (const [trial, selected] of order.entries()) {
    variant = selected;
    const browser = await chromium.launch({headless:true, ...(process.env.BENCH_CHROMIUM_PATH ? {executablePath:process.env.BENCH_CHROMIUM_PATH} : {})});
    try {
      const page = await browser.newPage();
      const system = await browser.newBrowserCDPSession();
      await page.goto(`http://127.0.0.1:${server.address().port}/`);
      const initial = await snapshot(system), memory = [initial];
      let running = true;
      const sampler = (async () => { while (running) { await new Promise(done => setTimeout(done, 100)); if (running) memory.push(await snapshot(system)); } })();
      const run = await page.evaluate(async () => {
        const { CtcInference } = await import('/ctc-inference.js');
        const client = new CtcInference();
        try {
          const samples = new Float32Array(await (await fetch('/input.f32')).arrayBuffer());
          const transferAvailable = typeof ArrayBuffer.prototype.transfer === 'function';
          const start = performance.now();
          await client.prepare();
          const ready = performance.now();
          const first = await client.infer(samples);
          const second = await client.infer(samples);
          const end = performance.now();
          let maxDiff = 0;
          for (let i=0;i<first.scores.length;i++) maxDiff=Math.max(maxDiff, Math.abs(first.scores[i]-second.scores[i]));
          await new Promise(done => setTimeout(done, 1000));
          return {transferAvailable, readyMs:ready-start, totalMs:end-start, frames:first.frames,
            vocab:first.vocab, maxRepeatDifference:maxDiff, scores:Array.from(first.scores)};
        } finally { client.close(); }
      });
      memory.push(await snapshot(system)); running = false; await sampler;
      if (!run.transferAvailable || run.frames !== 111 || run.vocab !== 32 || run.maxRepeatDifference !== 0) throw new Error(`invalid result ${trial}`);
      const logits = Buffer.alloc(run.scores.length*4); run.scores.forEach((x,i) => logits.writeFloatLE(x,i*4));
      run.logitsSha256 = hash(logits); delete run.scores;
      const result={trial,variant:selected,...run,baselinePssKb:initial.pssKb,
        maxSampledPssKb:memory.every(item=>item.pssKb !== null) ? Math.max(...memory.map(item=>item.pssKb)) : null,
        finalPssKb:memory.at(-1).pssKb,memory};
      results.push(result); await writeFile(join(output, `trial-${trial}.json`), JSON.stringify(result,null,2));
      console.error(`completed ${trial+1}/${order.length}: ${selected}`);
    } finally { await browser.close(); }
  }
  await writeFile(join(output,'summary.json'),JSON.stringify({order,results},null,2));
} finally { await new Promise(done=>server.close(done)); }
