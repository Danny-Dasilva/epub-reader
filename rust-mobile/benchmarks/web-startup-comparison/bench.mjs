// Same-text, process-isolated host exploration of the two web playback modes.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { readFile, stat, mkdir, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { resolve, join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const app = resolve(root, 'apps/web');
const voice = resolve(root, 'assets/android/models/phonon-31m-en');
const destination = process.argv[2] && resolve(process.argv[2]);
if (!destination) throw new Error('usage: node bench.mjs NEW_OUTPUT_DIR');
await mkdir(destination); // refuse to overwrite existing results
const voiceFiles = new Set(['config.json', 'tokenizer.json', 'model.q8.gguf', 'default-voice.safetensors']);
const paths = [
  'speech.js', 'aligned-playback.js', 'audio-clock.js', 'word-aligner.js',
  'alignment-service.js', 'alignment-service.worker.js', 'ctc-inference.js',
  'ctc-inference.worker.js', 'pkg/reader_web_bg.wasm', 'pkg/reader_web.js',
  'assets/ctc/model_uint8.onnx', 'vendor/onnxruntime-web/ort.min.mjs',
  'vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.mjs',
  'vendor/onnxruntime-web/ort-wasm-simd-threaded.jsep.wasm',
  'vendor/phonon-tts/index.js', 'vendor/phonon-tts/worker.js',
  'vendor/phonon-tts/wasm/phonon_tts.js', 'vendor/phonon-tts/wasm/phonon_tts_bg.wasm',
  'vendor/phonon-tts/wasm/phonon_tts_simd_bg.wasm',
  ...[...voiceFiles].map(name => `VOICE/${name}`),
];
async function hashes() {
  const result = {};
  for (const path of paths) {
    const file = path.startsWith('VOICE/') ? join(voice, path.slice(6)) : join(app, path);
    const hash = createHash('sha256');
    for await (const chunk of createReadStream(file)) hash.update(chunk);
    result[path] = hash.digest('hex');
  }
  return result;
}
const before = await hashes();
await writeFile(join(destination, 'hashes-before.json'), JSON.stringify(before, null, 2));
const server = createServer(async (request, response) => {
  const path = new URL(request.url, 'http://127.0.0.1').pathname;
  if (path === '/probe.html') { response.writeHead(200, { 'content-type': 'text/html' }); response.end('<!doctype html><title>Local benchmark</title>'); return; }
  const isVoice = path.startsWith('/test-model/');
  const name = isVoice ? path.slice('/test-model/'.length) : path.slice(1);
  if (name.includes('..') || (isVoice && !voiceFiles.has(name))) { response.writeHead(404).end(); return; }
  const file = resolve(isVoice ? voice : app, name);
  try {
    const size = (await stat(file)).size;
    const type = name.endsWith('.wasm') ? 'application/wasm' : /\.(?:mjs|js)$/.test(name) ? 'text/javascript' : 'application/octet-stream';
    response.writeHead(200, { 'content-type': type, 'content-length': size });
    createReadStream(file).pipe(response);
  } catch { response.writeHead(404).end(); }
});
await new Promise(done => server.listen(0, '127.0.0.1', done));
const results = [];
const order = ['serial', 'overlap', 'overlap', 'serial'];
const text = 'The lighthouse shines brightly.';

async function snapshot(session) {
  const processes = (await session.send('SystemInfo.getProcessInfo')).processInfo;
  const values = await Promise.all(processes.map(async process => {
    try {
      const source = await readFile(`/proc/${process.id}/smaps_rollup`, 'utf8');
      const kb = Number(source.match(/^Pss:\s+(\d+) kB/m)?.[1]);
      return { type: process.type, id: process.id, pssKb: Number.isFinite(kb) ? kb : null };
    } catch { return { type: process.type, id: process.id, pssKb: null }; }
  }));
  return { wallMs: Date.now(), processes: values,
    pssKb: values.every(item => item.pssKb !== null) ? values.reduce((sum, item) => sum + item.pssKb, 0) : null };
}

try {
  for (const [trial, mode] of order.entries()) {
    const browser = await chromium.launch({ headless: true, args: ['--autoplay-policy=no-user-gesture-required'],
      ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
    try {
      const context = await browser.newContext();
      const page = await context.newPage();
      const system = await browser.newBrowserCDPSession();
      await page.goto(`http://127.0.0.1:${server.address().port}/probe.html`);
      const samples = [await snapshot(system)];
      let running = true;
      const sampler = (async () => {
        while (running) {
          await new Promise(done => setTimeout(done, 150));
          if (running) samples.push(await snapshot(system));
        }
      })();
      await page.evaluate(async ({ mode, text }) => {
        const { SpeechPlayer } = await import('/speech.js');
        const { WordAlignmentClient } = await import('/alignment-service.js');
        if (mode === 'serial') WordAlignmentClient.prototype.prepare = async function () {};
        const model = { weights: { q8: '/test-model/model.q8.gguf' }, tokenizer: '/test-model/tokenizer.json',
          config: '/test-model/config.json', voices: { default: '/test-model/default-voice.safetensors' }, defaultVoice: 'default' };
        const started = performance.now();
        const state = window.measurement = { started, statuses: [], words: [], segments: [], firstWriteMs: null, firstSegmentMs: null, firstWordMs: null, samples: 0 };
        const originalCopy = AudioBuffer.prototype.copyToChannel;
        AudioBuffer.prototype.copyToChannel = function (pcm, ...rest) {
          state.samples += pcm.length;
          if (state.firstWriteMs === null) state.firstWriteMs = performance.now() - started;
          return originalCopy.call(this, pcm, ...rest);
        };
        const player = new SpeechPlayer(message => {
          if (!message.startsWith('Loading ')) state.statuses.push({ message, ms: performance.now() - started });
        }, { model, threads: 1, device: 'cpu' });
        const alignment = mode !== 'default' ? {
          createAligner: async () => new WordAlignmentClient(),
          onWarning: message => state.statuses.push({ message, ms: performance.now() - started }),
          onWord: (_segment, word) => { if (word) { state.words.push(word); if (state.firstWordMs === null) state.firstWordMs = performance.now() - started; } },
        } : null;
        window.run = player.play([{ chapter: 0, start: 0, text }], (index, segment) => {
          state.segments.push([index, segment.chapter, segment.start]);
          if (state.firstSegmentMs === null) state.firstSegmentMs = performance.now() - started;
        }, alignment).then(() => { state.finishedMs = performance.now() - started; });
      }, { mode, text });
      await page.waitForFunction(() => window.measurement?.finishedMs !== undefined, null, { timeout: 180_000 });
      const observation = await page.evaluate(() => window.measurement);
      samples.push(await snapshot(system));
      running = false;
      await sampler;
      if (!observation.statuses.some(item => item.message === 'Playback finished.') || observation.firstWriteMs === null ||
          (mode !== 'default' && (observation.firstWordMs === null || observation.words.length === 0)) ||
          observation.statuses.some(item => /failed|unavailable/i.test(item.message))) {
        throw new Error(`trial ${trial} did not complete normally: ${JSON.stringify(observation.statuses)}`);
      }
      const record = { trial, mode, text, observation, memorySamples: samples };
      results.push(record);
      await writeFile(join(destination, `trial-${trial}-${mode}.json`), JSON.stringify(record, null, 2));
      console.error(`completed ${trial + 1}/${order.length}: ${mode}`);
    } finally { await browser.close(); }
  }
  const after = await hashes();
  await writeFile(join(destination, 'hashes-after.json'), JSON.stringify(after, null, 2));
  if (JSON.stringify(before) !== JSON.stringify(after)) throw new Error('inputs changed during measurement');
  await writeFile(join(destination, 'summary.json'), JSON.stringify({ text, order, results: results.map(({ trial, mode, observation, memorySamples }) => ({
    trial, mode, firstWriteMs: observation.firstWriteMs, firstSegmentMs: observation.firstSegmentMs,
    firstWordMs: observation.firstWordMs, finishedMs: observation.finishedMs, samples: observation.samples,
    observedWords: observation.words.length, pssBaselineKb: memorySamples[0]?.pssKb,
    pssSampledMaxKb: memorySamples.some(item => item.pssKb !== null)
      ? Math.max(...memorySamples.filter(item => item.pssKb !== null).map(item => item.pssKb)) : null,
    pssIncompleteSamples: memorySamples.filter(item => item.pssKb === null).length,
  })) }, null, 2));
} finally { await new Promise(done => server.close(done)); }
