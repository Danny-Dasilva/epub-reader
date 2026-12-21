import { usePhonon } from './reader-test-controls.mjs';
// Reader integration with synthetic speech and a controlled audio clock.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 } });
  await usePhonon(page);
  await page.addInitScript(() => {
    window.fakeContexts = [];
    window.setInterval = fn => { window.timerTick = fn; return 1; };
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; window.fakeContexts.push(this); }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { const context = this; return { connect() {}, stop() {}, start() { context.started = true; } }; }
    };
  });
  await page.route('https://reader.example/vendor/phonon-tts/index.js', route => route.fulfill({
    contentType: 'text/javascript', body: `export class PhononTTS {
      static async load() { return { sampleRate: 1000, stream() {
        return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(400000); } };
      } }; }
    }`,
  }));
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/vendor/phonon-tts/index.js') return route.fallback();
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      return route.fulfill({ status: 200, contentType, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  const settings = page.locator('#reader-options > summary');
  const sleep = page.locator('#sleep');
  const countdown = page.getByRole('timer', { name: 'Sleep timer remaining' });
  const cancel = page.getByRole('button', { name: 'Cancel sleep timer' });
  await settings.click();
  await sleep.focus();
  await sleep.selectOption('5');
  assert.equal(await sleep.isHidden(), true);
  assert.equal(await cancel.evaluate(el => el === document.activeElement), true);
  await sleep.evaluate(el => { el.value = '15'; el.dispatchEvent(new Event('change', { bubbles: true })); });
  assert.equal(await sleep.inputValue(), '5', 'an old preset action cannot replace the active timer');
  await cancel.scrollIntoViewIfNeeded();
  assert.equal(await countdown.textContent(), '5:00 left');
  const target = await cancel.boundingBox();
  assert.ok(target && target.width >= 44 && target.height >= 44 && target.x >= 0 &&
    target.x + target.width <= 320 && target.y >= 0 && target.y + target.height <= 640, JSON.stringify(target));
  const panel = await page.locator('.settings-panel').evaluate(el => {
    const countdown = el.querySelector('#sleep-countdown').getBoundingClientRect();
    const bounds = el.getBoundingClientRect();
    return { width: el.clientWidth, scrollWidth: el.scrollWidth, left: bounds.left, right: bounds.right,
      countdownLeft: countdown.left, countdownRight: countdown.right };
  });
  assert.ok(panel.scrollWidth <= panel.width && panel.countdownLeft >= panel.left &&
    panel.countdownRight <= panel.right, JSON.stringify(panel));
  await page.evaluate(() => window.timerTick());
  assert.equal(await countdown.textContent(), '5:00 left');
  if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'sleep-initial-320.png') });
  await cancel.click();
  assert.equal(await sleep.inputValue(), 'off');
  assert.equal(await sleep.isVisible(), true);
  assert.equal(await countdown.isHidden(), true);
  assert.equal(await sleep.evaluate(el => el === document.activeElement), true);
  await sleep.selectOption('chapter');
  assert.equal(await countdown.textContent(), 'End of chapter');
  await cancel.click();
  await sleep.selectOption('5');
  await settings.click();
  await page.locator('#play').click();
  await page.waitForFunction(() => window.fakeContexts[0]?.state === 'running' && window.fakeContexts[0].started);
  await page.evaluate(() => { window.fakeContexts[0].currentTime = 60.25; window.timerTick(); });
  assert.equal(await page.locator('#sleep-countdown').textContent(), '4:00 left');
  await page.locator('#play').click();
  await page.waitForFunction(() => window.fakeContexts[0].state === 'suspended');
  await page.evaluate(() => { window.timerTick(); window.timerTick(); });
  await settings.click();
  await cancel.scrollIntoViewIfNeeded();
  assert.equal(await countdown.textContent(), '4:00 left');
  if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'sleep-paused-320.png') });
  await settings.click();
  await page.locator('#play').click();
  await page.waitForFunction(() => window.fakeContexts[0].state === 'running');
  await page.evaluate(() => { window.fakeContexts[0].currentTime = 100.25; });
  // The seek accounts for the final 40 seconds before the next timer tick.
  await page.locator('#sentence-1').click();
  assert.equal(await page.locator('#sleep-countdown').textContent(), '3:20 left');
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  await page.waitForFunction(() => window.fakeContexts[1]?.state === 'running' && window.fakeContexts[1].started);
  await page.evaluate(() => { window.fakeContexts[1].currentTime = 200.25; });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.fakeContexts[1].state === 'suspended');
  // The delayed callback still accounts for speech rendered before pause.
  await page.evaluate(() => window.timerTick());
  assert.equal(await sleep.inputValue(), 'off');
  assert.equal(await countdown.isHidden(), true);
  assert.equal(await page.locator('#status').textContent(), 'Sleep timer finished.');
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  await settings.click();
  await sleep.selectOption('10');
  assert.equal(await countdown.textContent(), '10:00 left');
  await page.reload();
  await page.locator('#reader-view').waitFor();
  await settings.click();
  assert.equal(await sleep.inputValue(), 'off');
  assert.equal(await countdown.isHidden(), true);
  console.log('Web sleep countdown, cancellation, paused hold, seek and delayed expiry at 175% text: passed');
} finally { await browser.close(); }
