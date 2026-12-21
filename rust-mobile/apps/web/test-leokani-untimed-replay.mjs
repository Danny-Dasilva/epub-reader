// Real local Leokani WASM inference with a fake Web Audio output clock.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const server = createServer(async (request, response) => {
  const path = decodeURIComponent(new URL(request.url, 'http://localhost').pathname);
  if (path.includes('..')) return response.writeHead(400).end();
  const file = path === '/' ? 'index.html' : path.slice(1);
  try {
    const body = await readFile(join(root, file));
    const type = file.endsWith('.wasm') ? 'application/wasm' : /\.(m?js)$/.test(file) ? 'text/javascript' : file.endsWith('.json') ? 'application/json' : 'text/html';
    response.writeHead(200, { 'content-type': type }).end(body);
  } catch { response.writeHead(404).end(); }
});
await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
let browser;
try {
  browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
  const page = await browser.newPage();
  await page.addInitScript(() => {
    window.requests = [];
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function(message, ...rest) {
      if (message?.stream && typeof message.text === 'string') window.requests.push({ text: message.text, aligned: message.aligned });
      return post.call(this, message, ...rest);
    };
    window.contexts = [];
    window.pcmCopies = [];
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.scheduled = 0; window.contexts.push(this); }
      async resume() { this.state = 'running'; }
      async close() { this.state = 'closed'; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel(pcm) { if (!pcm.length || !pcm.every(Number.isFinite)) throw Error('invalid PCM'); window.pcmCopies.push(pcm.slice()); } }; }
      createBufferSource() { const owner = this; return { connect() {}, stop() {}, start() { owner.scheduled++; } }; }
    };
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.evaluate(async () => {
    const { SpeechPlayer } = await import('./speech.js');
    window.player = new SpeechPlayer(() => {});
    window.text = 'The lighthouse shines brightly.';
    window.retained = 0;
    window.start = aligned => {
      const callbacks = aligned ? { onWarning() {}, onWarningClear() {}, onWord() {} } : null;
      void window.player.play([{ chapter: 0, start: 0, text: window.text }], () => {}, callbacks, 'leokani', { onRetained() { window.retained++; } });
    };
    window.start(false);
  });
  await page.waitForFunction(() => window.retained === 1, { timeout: 120000 });
  assert.deepEqual(await page.evaluate(() => window.requests), [{ text: 'The lighthouse shines brightly.', aligned: false }]);
  assert.deepEqual(await page.evaluate(() => [window.player.hasPrepared('leokani', window.text, false), window.player.hasPrepared('leokani', window.text, true)]), [true, false]);
  await page.evaluate(() => { window.player.stop(); window.start(false); });
  await page.waitForFunction(() => window.retained === 2, { timeout: 120000 });
  assert.equal(await page.evaluate(() => window.contexts[1].scheduled), 1);
  assert.equal(await page.evaluate(() => window.requests.length), 1, 'untimed replay must use cached audio');
  assert.equal(await page.evaluate(() => window.pcmCopies.length === 2 && window.pcmCopies[0].length === window.pcmCopies[1].length &&
    window.pcmCopies[0].every((sample, index) => Object.is(sample, window.pcmCopies[1][index]))), true, 'replay preserves the generated PCM');
  await page.evaluate(() => { window.player.stop(); window.start(true); });
  await page.waitForFunction(() => window.retained === 3, { timeout: 120000 });
  assert.deepEqual(await page.evaluate(() => window.requests), [
    { text: 'The lighthouse shines brightly.', aligned: false },
    { text: 'The lighthouse shines brightly.', aligned: true },
  ]);
  assert.equal(await page.evaluate(() => window.player.hasPrepared('leokani', window.text, true)), true);
  assert.ok(await page.evaluate(async () => {
    const { preparedKey } = await import('./prepared-model.js');
    const entry = window.player.prepared.get(preparedKey('leokani', window.text));
    return entry?.chunks?.some(chunk => chunk.timing?.ranges?.length > 0 && !chunk.timing.warning);
  }), 'new aligned entry contains model word ranges');
  await page.evaluate(() => window.player.stop());
  console.log('Real Leokani untimed replay and later fresh timed synthesis: passed');
} finally {
  if (browser) await browser.close();
  await new Promise(resolve => server.close(resolve));
}
