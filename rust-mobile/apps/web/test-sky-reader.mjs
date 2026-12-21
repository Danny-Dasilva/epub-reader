// Real Sky worker + model in a browser, with a simulated output clock.
import { stopPlayback } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const root = dirname(fileURLToPath(import.meta.url));
const duration = Promise.withResolvers();
const decoder = Promise.withResolvers();
const server = createServer(async (request, response) => {
  const name = new URL(request.url, 'http://127.0.0.1').pathname.slice(1) || 'index.html';
  if (name.includes('..')) { response.writeHead(404).end(); return; }
  const file = resolve(root, name);
  try {
    if (name === 'vendor/sky/duration.onnx') await duration.promise;
    if (name === 'vendor/sky/decode.onnx') await decoder.promise;
    const size = (await stat(file)).size;
    const type = name.endsWith('.wasm') ? 'application/wasm' : /\.(?:mjs|js)$/.test(name) ? 'text/javascript' : name.endsWith('.html') ? 'text/html' : 'application/octet-stream';
    response.writeHead(200, { 'content-type': type, 'content-length': size }); createReadStream(file).pipe(response);
  } catch { response.writeHead(404).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 } });
  await page.addInitScript(() => {
    window.contexts = [];
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.scheduled = 0; this.stopped = 0; window.contexts.push(this); }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel(pcm) { if (!pcm.length || !pcm.every(Number.isFinite)) throw Error('invalid PCM'); } }; }
      createBufferSource() { const owner = this; return { playbackRate: { value: 1 }, connect() {}, stop() { owner.stopped++; }, start() { owner.scheduled++; } }; }
    };
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.waitForFunction(() => !!navigator.serviceWorker.controller);
  assert.equal(await page.evaluate(() => localStorage.getItem('narrator-web-voice')), null);
  assert.equal(await page.locator('#voice').inputValue(), 'sky');
  assert.equal(await page.locator('#voice option:checked').textContent(), 'Sky v3');
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  await page.locator('#reader-options > summary').click();
  assert.equal(await page.locator('#sky-note').isVisible(), true);
  assert.equal(await page.locator('#generation-rate').inputValue(), '105');
  await page.locator('#reader-options > summary').click();
  const meter = page.getByRole('progressbar', { name: 'Voice loading' });
  await page.getByText('Loading Sky duration model 33%', { exact: true }).waitFor();
  assert.equal(await meter.getAttribute('value'), '33');
  duration.resolve();
  await page.getByText('Loading Sky decoder 67%', { exact: true }).waitFor();
  assert.equal(await meter.getAttribute('value'), '67');
  assert.match(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /Loading Sky decoder 67%/);
  assert.equal(await page.locator('#play').isVisible(), true);
  if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'sky-loading-320.png') });
  decoder.resolve();
  await meter.waitFor({ state: 'hidden' });
  console.log('Sky reported 33% and 67% while the real duration and decoder model loads were held at 320 px');
  await page.waitForFunction(() => /Retained audio: [1-9]/.test(document.querySelector('#chapter-retained')?.textContent ?? ''),
    null, { timeout: 120000 });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.scheduled > 0 || document.querySelector('#status').textContent.startsWith('Playback failed:'), null, { timeout: 120000 });
  const status = await page.locator('#status').textContent();
  assert.ok(await page.evaluate(() => window.contexts[0]?.scheduled > 0), status);
  assert.equal(status, 'Starting playback…');
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.state === 'suspended');
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.state === 'running');
  await page.locator('#reader-options > summary').click();
  await page.selectOption('#generation-rate', '150');
  assert.equal(await page.locator('#playback-rate').textContent(), '1×');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.match(await page.locator('#status').textContent(), /TTS speed changed/);
  await page.locator('#reader-options > summary').click();
  await page.waitForFunction(() => window.contexts[0]?.state === 'closed');
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[1]?.scheduled > 0 || document.querySelector('#status').textContent.startsWith('Playback failed:'), null, { timeout: 120000 });
  assert.ok(await page.evaluate(() => window.contexts[1]?.scheduled > 0), await page.locator('#status').textContent());
  await stopPlayback(page);
  await page.waitForFunction(() => window.contexts[1]?.state === 'closed');
  await page.locator('#play').click();
  await stopPlayback(page);
  const scheduledAtStop = await page.evaluate(() => window.contexts[2].scheduled);
  await page.waitForTimeout(1500);
  assert.equal(await page.evaluate(() => window.contexts[2].state), 'closed');
  assert.equal(await page.evaluate(() => window.contexts[2].scheduled), scheduledAtStop,
    'stopped Sky session must not schedule late audio');
  // Model assets are cached after the reader loads Sky for the first time.
  await page.waitForFunction(async () => {
    const cache = await caches.open('narrator-rust-web-voices-v1');
    return !!(await cache.match('./vendor/sky/decode.onnx')) && !!(await cache.match('./vendor/sky/duration.onnx'));
  }, null, { timeout: 30000 });
  await page.context().setOffline(true);
  const offline = await page.evaluate(async () => {
    const { SkyClient } = await import('./sky-client.js');
    const client = new SkyClient(), signal = new AbortController().signal;
    try { let samples=0; for await (const pcm of client.stream('The ocean rolls gently.', { signal })) samples += pcm.length; return samples; }
    finally { client.close(); }
  });
  assert.equal(offline, 51456);
  await page.reload();
  assert.equal(await page.locator('#voice').inputValue(), 'sky');
  assert.equal(await page.locator('#generation-rate').inputValue(), '150');
  assert.equal(await page.locator('#sky-note').evaluate(node => node.hidden), false);
  console.log(`Sky reader changed TTS speed during playback, regenerated, stopped without late audio, and restored voice and speed offline (${offline} samples)`);
  await page.evaluate(() => localStorage.setItem('narrator-web-voice', 'phonon'));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  assert.equal(await page.locator('#voice').inputValue(), 'phonon');
  console.log('An existing Phonon preference overrides the new Sky v3 default offline');
} finally { duration.resolve(); decoder.resolve(); await browser.close(); await new Promise(resolve => server.close(resolve)); }
