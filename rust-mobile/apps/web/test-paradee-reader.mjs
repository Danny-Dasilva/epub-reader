// Real Paradee + CTC worker + Web Audio scheduling integration.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { mkdir, stat } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const output = process.env.NARRATOR_RUN_OUT;
if (output) await mkdir(output, { recursive: true });
const server = createServer(async (request, response) => {
  const path = new URL(request.url, 'http://127.0.0.1').pathname;
  const name = path === '/' ? 'index.html' : path.slice(1);
  if (name.includes('..')) { response.writeHead(404).end(); return; }
  const file = resolve(root, name);
  try {
    const size = (await stat(file)).size;
    const type = name.endsWith('.wasm') ? 'application/wasm' : /\.(?:mjs|js)$/.test(name) ? 'text/javascript' : name.endsWith('.html') ? 'text/html' : 'application/octet-stream';
    response.writeHead(200, { 'content-type': type, 'content-length': size });
    createReadStream(file).pipe(response);
  } catch { response.writeHead(404).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, args: ['--autoplay-policy=no-user-gesture-required'], ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 } });
  page.on('pageerror', error => console.error(error));
  await page.addInitScript(() => {
    localStorage.setItem('narrator-web-word-highlights', 'on');
    localStorage.setItem('narrator-web-volume', '0');
    window.preparationMessages = new Set();
    window.bufferedVoiceLoads = [];
    const NativeWorker = window.Worker;
    const { set: setMessageHandler } = Object.getOwnPropertyDescriptor(NativeWorker.prototype, 'onmessage');
    window.Worker = class extends NativeWorker {
      constructor(url, options) {
        super(url, options);
        this.isParadee = String(url).endsWith('paradee.worker.js');
      }
      set onmessage(handler) {
        if (!this.isParadee || typeof handler !== 'function') {
          setMessageHandler.call(this, handler);
          return;
        }
        setMessageHandler.call(this, event => {
          const progress = event.data?.progress;
          const queue = document.querySelector('#chapter-queue')?.textContent;
          const buffered = progress?.phase === 'loading' && /[1-9]\d* queued/.test(queue);
          handler.call(this, event);
          if (buffered) window.bufferedVoiceLoads.push({
            phase: progress.file,
            indicator: !document.querySelector('#voice-loading').hidden,
            spinner: document.querySelector('#play').hasAttribute('data-loading'),
          });
        });
      }
    };
    const nodeText = ['#chapter-activity', '#voice-loading-label', '#chapter-position'];
    window.addEventListener('DOMContentLoaded', () => {
      const observe = () => nodeText.forEach(selector => {
        const message = document.querySelector(selector)?.textContent;
        if (message) window.preparationMessages.add(message);
      });
      new MutationObserver(observe).observe(document.body, { subtree: true, characterData: true, childList: true });
    });
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForFunction(() => document.querySelector('#voice').value === 'paradee');
  console.log('Fresh profile selected staged Paradee');
  await page.locator('#file').setInputFiles(resolve(root, '../../../e2e/fixtures/sample.epub'));
  const track = page.locator('#chapter-track');
  await page.waitForFunction(() => document.querySelector('#chapter-track').max === '13');
  const initial = await track.boundingBox();
  await page.waitForFunction(() => document.querySelector('#chapter-tts').textContent === 'TTS: 13/13 (100%)' &&
    document.querySelector('#chapter-aligned').textContent === 'STT: 13/13 (100%)', null, { timeout: 110_000 });
  assert.deepEqual(await track.boundingBox(), initial, 'track moved between cold and prepared');
  assert.match(await page.locator('#chapter-queue').textContent(), /13 ready/);
  const prepLog = await page.evaluate(() => [...window.preparationMessages].filter(message => /Paradee|preparing/.test(message)).slice(0, 16));
  assert.ok(prepLog.some(message => message.includes('Paradee')), prepLog.join('\n'));
  console.log('Prepared and acoustically aligned 13/13. Track bounds', initial, prepLog);
  await page.locator('#play').click();
  await page.waitForFunction(() => CSS.highlights.get('narrator-spoken-word')?.size > 0 &&
    /queued.*ready ahead/.test(document.querySelector('#chapter-queue').textContent), null, { timeout: 35_000 });
  if (output) await page.screenshot({ path: resolve(output, 'playing-320.png') });
  await page.locator('#play').click();
  await page.waitForFunction(() => {
    const queue = document.querySelector('#chapter-queue').textContent;
    return document.querySelector('#play').textContent === 'Resume' &&
      /queued.*ready ahead/.test(queue) && !/preparing|to prepare/.test(queue);
  });
  await page.waitForFunction(() => window.bufferedVoiceLoads.length > 0);
  const bufferedLoads = await page.evaluate(() => window.bufferedVoiceLoads);
  assert.ok(bufferedLoads.every(load => !load.indicator && !load.spinner), JSON.stringify(bufferedLoads));
  const committed = await track.inputValue();
  const queue = await page.locator('#chapter-queue').textContent();
  const box = await track.boundingBox();
  const at = target => ({ x: box.x + box.width * (target - 0.5) / 13, y: box.y + box.height / 2 });
  const target = at(9);
  await page.mouse.move(target.x, target.y);
  await page.mouse.down();
  await page.locator('#chapter-seek-preview').waitFor({ state: 'visible' });
  assert.match(await page.locator('#chapter-preview-position').textContent(), /Seek to sentence 9\/13/);
  assert.match(await page.locator('#chapter-preview-state').textContent(), /ASR Ready|Aligned/);
  assert.equal(await track.inputValue(), committed);
  assert.equal(await page.locator('#chapter-queue').textContent(), queue);
  assert.deepEqual(await track.boundingBox(), box);
  if (output) await page.screenshot({ path: resolve(output, 'held-320.png') });
  await page.keyboard.press('Escape');
  await page.mouse.up();
  assert.equal(await track.inputValue(), committed);
  assert.equal(await page.locator('#chapter-seek-preview').isHidden(), true);
  const release = at(10);
  await page.mouse.click(release.x, release.y);
  await page.waitForFunction(() => document.querySelector('#chapter-track').value === '10', null, { timeout: 25_000 });
  console.log('PASS pause, retained queue, held preview, cancel, seek release at sentence 10', committed, queue);
} finally { await browser.close(); await new Promise(resolve => server.close(resolve)); }
