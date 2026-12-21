import { usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = dirname(fileURLToPath(import.meta.url));
const output = process.env.NARRATOR_RUN_OUT;
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });

try {
  const page = await browser.newPage({ viewport: { width: 640, height: 210 }, hasTouch: true });
  await usePhonon(page);
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/vendor/phonon-tts/index.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `export class PhononTTS { static async load({onProgress}) {
        onProgress({ file: 'voice', loaded: 35, total: 100 });
        await new Promise(resolve => { globalThis.finishTestVoiceLoad = resolve; });
        return { sampleRate: 24000, stream() { return { cancel() {}, async *[Symbol.asyncIterator]() {
          yield new Float32Array(24000);
        } }; } };
      } }` });
    }
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try {
      const type = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      await route.fulfill({ status: 200, contentType: type, body: await readFile(join(root, file)) });
    } catch { await route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));

  const bounds = selector => page.locator(selector).evaluate(el => el.getBoundingClientRect().toJSON());
  const capture = name => output && page.screenshot({ path: join(output, `${name}.png`) });
  const track = page.locator('#chapter-track');
  const details = page.locator('.chapter-details > summary');
  const detailsBody = page.locator('#chapter-details-body');
  const preview = page.locator('#chapter-seek-preview');
  const checkRail = async (width, height) => {
    const rail = await bounds('#player-footer');
    assert.ok(rail.top === 0 && rail.bottom === height && rail.left > 180 && rail.right === width, JSON.stringify(rail));
    const header = await bounds('.reader-header');
    const reader = await bounds('#reader-view');
    assert.ok(header.right <= rail.left && reader.right <= rail.left && header.bottom + 80 < height);
    const controls = await page.locator('.transport > button, .transport > #reader-options > summary')
      .evaluateAll(items => items.map(el => el.getBoundingClientRect().toJSON()));
    assert.equal(controls.length, 7);
    assert.ok(controls.every(r => r.top === controls[0].top && r.bottom <= height && r.left >= rail.left &&
      r.right <= width && r.width >= 44 && r.height >= 44), JSON.stringify(controls));
    const trackBox = await bounds('#chapter-track');
    assert.ok(trackBox.top >= 0 && trackBox.height >= 44 && trackBox.right <= width);
    for (const selector of ['#chapter-position', '#chapter-eta', '#chapter-queue', '#chapter-tts-compact']) {
      const box = await bounds(selector);
      assert.ok(box.height > 0 && box.top >= trackBox.bottom && box.bottom <= controls[0].top &&
        box.left >= rail.left && box.right <= width, `${selector}: ${JSON.stringify(box)}`);
    }
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width);
    return rail;
  };

  const progress = page.getByRole('progressbar', { name: 'Voice loading' });
  await progress.waitFor();
  const rail = await checkRail(640, 210);
  const loading = await bounds('#voice-loading');
  const nextWhileLoading = await bounds('#next-chapter');
  const trackWhileLoading = await bounds('#chapter-track');
  assert.ok(loading.left >= 0 && loading.right <= rail.left && loading.bottom <= 210 &&
    loading.height >= 14, JSON.stringify(loading));
  assert.equal(await progress.getAttribute('value'), '35');
  await capture('landscape-210-loading');
  await page.mouse.move(trackWhileLoading.left + trackWhileLoading.width * .75, trackWhileLoading.top + 22);
  await page.mouse.down();
  await preview.waitFor();
  assert.match(await preview.textContent(), /sentence 10\/13 · Waiting/);
  await page.evaluate(() => globalThis.finishTestVoiceLoad());
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '13 ready' &&
    document.querySelector('#voice-loading').hidden);
  assert.deepEqual(await bounds('#next-chapter'), nextWhileLoading);
  assert.deepEqual(await bounds('#chapter-track'), trackWhileLoading);
  assert.match(await preview.textContent(), /sentence 10\/13 · TTS Ready/);
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await preview.waitFor({ state: 'hidden' });
  assert.match(await page.locator('#chapter-position').textContent(), /^Sentence 1\/13 /);
  await capture('landscape-210-ready');
  const position = await page.locator('#chapter-position').textContent();
  const queue = await page.locator('#chapter-queue').textContent();
  const tab = await page.context().newCDPSession(page);
  const trackBox = await bounds('#chapter-track');
  const sendTouch = (type, fraction) => tab.send('Input.dispatchTouchEvent', {
    type, touchPoints: fraction == null ? [] : [{ x: trackBox.left + trackBox.width * fraction, y: trackBox.top + 22 }],
  });
  await sendTouch('touchStart', 0.2);
  await sendTouch('touchMove', 0.75);
  await preview.waitFor();
  const held = await bounds('#chapter-seek-preview');
  assert.ok(held.left >= 0 && held.right <= rail.left && held.top >= (await bounds('.reader-header')).bottom &&
    held.bottom <= 210, JSON.stringify(held));
  assert.equal(await page.locator('#chapter-position').textContent(), position);
  assert.equal(await page.locator('#chapter-queue').textContent(), queue);
  assert.match(await preview.textContent(), /sentence 10\/13 · TTS Ready/);
  await capture('landscape-210-held');
  await sendTouch('touchCancel');
  await preview.waitFor({ state: 'hidden' });
  assert.equal(await page.locator('#chapter-position').textContent(), position);
  await sendTouch('touchStart', 0.2);
  await sendTouch('touchMove', 0.75);
  await sendTouch('touchEnd');
  await page.waitForFunction(() => document.querySelector('#chapter-track').value === '10');
  await preview.waitFor({ state: 'hidden' });
  await track.focus();
  await page.keyboard.press('ArrowLeft');
  await page.waitForFunction(() => document.querySelector('#chapter-track').value === '9');
  const play = page.locator('#play');
  await play.tap();
  assert.equal(await play.getAttribute('title'), 'Resume');
  assert.match(await page.locator('#chapter-queue').textContent(), /\d+ queued · \d+ ready ahead/);

  await details.tap();
  await detailsBody.waitFor();
  const panel = await bounds('#chapter-details-body');
  assert.ok(panel.left === 0 && panel.right <= rail.left && panel.height >= 100, JSON.stringify(panel));
  assert.equal(await detailsBody.evaluate(el => {
    const rect = el.getBoundingClientRect();
    return el.contains(document.elementFromPoint(rect.left + 20, rect.top + 20));
  }), true);
  assert.equal(await page.locator('#reader-view').isHidden(), true);
  await details.focus();
  await page.keyboard.press('Tab');
  assert.equal(await detailsBody.evaluate(el => el === document.activeElement), true);
  await page.keyboard.press('End');
  await page.waitForFunction(() => {
    const el = document.querySelector('#chapter-details-body');
    return el.scrollHeight - el.clientHeight - el.scrollTop <= 1;
  });
  assert.deepEqual(await bounds('#chapter-track'), trackBox);
  assert.equal(await track.inputValue(), '9');
  await capture('landscape-210-details');
  await page.setViewportSize({ width: 800, height: 320 });
  assert.ok((await bounds('#chapter-details-body')).left >= (await bounds('#player-footer')).left);
  await checkRail(800, 320);
  assert.equal(await detailsBody.evaluate(el => el === document.activeElement), true);
  assert.equal(await page.locator('#reader-view').isVisible(), true);
  await capture('landscape-320-details');
  await details.tap();

  await page.setViewportSize({ width: 640, height: 210 });
  await page.locator('#show-search').tap();
  const search = await bounds('#book-search');
  assert.ok(search.right <= rail.left && search.bottom <= 210 && search.height >= 44, JSON.stringify(search));
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('#book-search').isHidden(), true);
  await page.locator('#playback-rate').tap();
  const speed = await bounds('#playback-speed-menu');
  assert.ok(speed.right < rail.left && speed.bottom <= 210 && speed.height >= 88, JSON.stringify(speed));
  await page.getByRole('button', { name: '1.5×', exact: true }).tap();
  assert.equal(await page.locator('#playback-rate').textContent(), '1.5×');
  await page.locator('.transport #reader-options > summary').tap();
  const settings = await bounds('.transport .settings-panel');
  assert.ok(settings.right < rail.left && settings.bottom <= 210 && settings.height >= 88, JSON.stringify(settings));
  await page.locator('#theme').selectOption('sepia');
  assert.equal(await page.locator('html').getAttribute('data-theme'), 'sepia');
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('.transport .settings-panel').isHidden(), true);

  await details.tap();
  await sendTouch('touchStart', 0.2);
  await sendTouch('touchMove', 0.55);
  await preview.waitFor();
  assert.match(await preview.textContent(), /sentence 8\/13/);
  assert.equal(await track.inputValue(), '9');
  await page.setViewportSize({ width: 320, height: 640 });
  await preview.waitFor({ state: 'hidden' });
  assert.equal(await page.locator('#player-footer').getAttribute('data-seek-held'), null);
  await sendTouch('touchEnd');
  assert.equal(await page.locator('.chapter-details').evaluate(el => el.open), true);
  assert.equal(await track.inputValue(), '9');
  assert.equal(await play.getAttribute('title'), 'Resume');
  const portrait = await bounds('#player-footer');
  assert.ok(portrait.top > 0 && portrait.left === 0 && portrait.right === 320 && portrait.bottom === 640);
  console.log('Web short landscape: reading space, transport, readiness, touch seek/cancel/release, Details, search, speed, settings and resize while seeking passed');
} finally { await browser.close(); }
