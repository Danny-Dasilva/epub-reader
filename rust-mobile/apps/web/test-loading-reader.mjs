import { stopPlayback, usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 } });
  await usePhonon(page);
  await page.addInitScript(() => {
    window.contexts = [];
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.scheduled = 0; window.contexts.push(this); }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { const owner = this; return { connect() {}, stop() {}, start() { owner.scheduled++; } }; }
    };
  });
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/vendor/phonon-tts/index.js') return route.fulfill({ contentType: 'text/javascript', body: `
      export class PhononTTS { static async load({ onProgress }) {
        window.modelProgress = onProgress;
        onProgress({ file: 'voice', loaded: 25, total: 100 });
        await new Promise(resolve => { window.releaseModel = resolve; });
        return { sampleRate: 24000, stream() { return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(2400); } }; } };
      } }` });
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try { return route.fulfill({ status: 200, contentType: file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html', body: await readFile(join(root, file)) }); }
    catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => window.releaseModel);
  const meter = page.getByRole('progressbar', { name: 'Voice loading' });
  const play = page.locator('#play');
  const ringAnimation = () => play.evaluate(el => getComputedStyle(el, '::after').animationName);
  assert.equal(await meter.count(), 1);
  assert.equal(await meter.getAttribute('value'), '25');
  assert.match(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /Loading voice 25%/);
  assert.equal(await play.getAttribute('aria-describedby'), 'voice-loading-label');
  assert.equal(await ringAnimation(), 'voice-loading-spin');
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await page.waitForFunction(() => document.querySelector('#voice-loading-label').textContent === 'Loading voice 25%' &&
    document.querySelector('#status').textContent === '');
  const pause = page.getByRole('button', { name: 'Pause', exact: true });
  const loadingBounds = await pause.boundingBox();
  assert.ok(loadingBounds.width >= 44 && loadingBounds.height >= 44);
  await pause.click();
  const resume = page.getByRole('button', { name: 'Resume', exact: true });
  assert.deepEqual(await resume.boundingBox(), loadingBounds);
  assert.equal(await ringAnimation(), 'none');
  assert.equal(await meter.getAttribute('value'), '25');
  await resume.click();
  assert.equal(await ringAnimation(), 'voice-loading-spin');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  assert.equal(await ringAnimation(), 'none');
  assert.equal(await play.evaluate(el => getComputedStyle(el, '::after').borderTopColor), 'rgba(0, 0, 0, 0)');
  assert.equal(await play.getAttribute('data-loading'), '');
  await page.evaluate(() => window.modelProgress({ file: 'voice', loaded: 70, total: 100 }));
  assert.equal(await page.locator('#status').textContent(), '');
  assert.equal(await page.locator('#voice-loading-label').textContent(), 'Loading voice 70%');
  assert.equal(await meter.getAttribute('value'), '70');
  await page.evaluate(() => window.modelProgress({ file: 'Leokani pronunciation', loaded: 70, total: 100 }));
  assert.equal(await page.locator('#voice-loading-label').textContent(), 'Loading Leokani pronunciation 70%');
  const chrome = await page.evaluate(() => {
    const { top: trackTop, bottom: timelineBottom } = document.querySelector('#chapter-timeline').getBoundingClientRect();
    const { top: transportTop, bottom: transportBottom } = document.querySelector('.transport').getBoundingClientRect();
    const { top: loadingTop, bottom: loadingBottom } = document.querySelector('#voice-loading').getBoundingClientRect();
    const { bottom: detailsBottom } = document.querySelector('.chapter-details-toggle').getBoundingClientRect();
    return { detailsBottom, trackTop, timelineBottom, transportTop, transportBottom, loadingTop, loadingBottom };
  });
  assert.ok(chrome.loadingTop >= 0 && chrome.loadingBottom <= chrome.trackTop &&
    chrome.detailsBottom <= chrome.timelineBottom && chrome.timelineBottom <= chrome.transportTop &&
    chrome.transportBottom <= 640, JSON.stringify(chrome));
  if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'loading-transport-320.png') });
  await page.evaluate(() => window.modelProgress({ file: 'voice', loaded: 70 }));
  assert.equal(await meter.getAttribute('value'), null);
  assert.equal(await page.locator('#voice-loading-label').textContent(), 'Loading voice…');
  await stopPlayback(page);
  await page.evaluate(() => window.modelProgress({ file: 'voice', loaded: 80, total: 100 }));
  await page.waitForFunction(() => document.querySelector('#voice-loading-label').textContent === 'Loading voice 80%');
  assert.equal(await page.locator('#status').textContent(), 'Playback stopped.');
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#voice-loading-label').textContent === 'Loading voice 80%' &&
    document.querySelector('#status').textContent === '');
  const next = page.locator('#next-chapter');
  const nextWhileLoading = await next.boundingBox();
  const track = page.locator('#chapter-track');
  const railWhileLoading = await track.boundingBox();
  const seekX = railWhileLoading.x + railWhileLoading.width * .7;
  const seekY = railWhileLoading.y + railWhileLoading.height / 2;
  const loadingPosition = await page.locator('#chapter-position').textContent();
  const loadingQueue = await page.locator('#chapter-queue').textContent();
  const preview = page.locator('#chapter-seek-preview');
  const setTabHidden = hidden => page.evaluate(value => {
    Object.defineProperty(document, 'hidden', { value, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  }, hidden);
  await page.mouse.move(seekX, seekY);
  await page.mouse.down();
  assert.equal(await preview.isVisible(), true);
  await setTabHidden(true);
  assert.equal(await preview.isHidden(), true, 'hiding the tab cancels the held seek during voice loading');
  assert.equal(await play.textContent(), 'Resume');
  assert.equal(await meter.getAttribute('value'), '80');
  await setTabHidden(false);
  await page.mouse.up();
  assert.equal(await play.textContent(), 'Pause');
  assert.equal(await page.locator('#chapter-position').textContent(), loadingPosition);
  assert.equal(await page.locator('#chapter-queue').textContent(), loadingQueue);
  assert.equal(await page.locator('#voice-loading-label').textContent(), 'Loading voice 80%');
  const setBackgroundPlayback = checked => page.locator('#background-playback').evaluate((setting, value) => {
    setting.checked = value;
    setting.dispatchEvent(new Event('change', { bubbles: true }));
  }, checked);
  await setBackgroundPlayback(true);
  await page.mouse.move(seekX, seekY);
  await page.mouse.down();
  assert.equal(await preview.isVisible(), true);
  await setTabHidden(true);
  assert.equal(await preview.isHidden(), true, 'background playback still cancels a held seek');
  assert.equal(await play.textContent(), 'Pause');
  await setTabHidden(false);
  await page.mouse.up();
  assert.equal(await page.locator('#chapter-position').textContent(), loadingPosition);
  assert.equal(await page.locator('#chapter-queue').textContent(), loadingQueue);
  await setBackgroundPlayback(false);
  await page.evaluate(() => window.releaseModel());
  await page.waitForFunction(() => window.contexts.at(-1)?.scheduled > 0);
  assert.equal(await page.locator('#status').textContent(), 'Starting playback…');
  assert.equal(await meter.count(), 0);
  assert.deepEqual(await next.boundingBox(), nextWhileLoading);
  assert.deepEqual(await play.boundingBox(), loadingBounds);
  const readyRail = await track.boundingBox();
  assert.deepEqual({ ...readyRail, y: railWhileLoading.y }, railWhileLoading);
  assert.ok(Math.abs(readyRail.y - railWhileLoading.y) < .125, JSON.stringify({ railWhileLoading, readyRail }));
  assert.match(await page.locator('#chapter-position').textContent(), /^Sentence 1\/13 /);
  assert.equal(await play.getAttribute('data-loading'), null);
  assert.equal(await play.getAttribute('aria-describedby'), null);
  const previousContexts = await page.evaluate(() => window.contexts.length);
  await page.mouse.click(seekX, seekY);
  await page.waitForFunction(() => document.querySelector('#chapter-position').textContent.startsWith('Sentence 10/13'));
  await page.waitForFunction(count => window.contexts.length > count && window.contexts.at(-1)?.scheduled > 0, previousContexts);
  await page.evaluate(() => { window.contexts.at(-1).currentTime = 0.1; });
  await page.waitForFunction(() => document.querySelector('#sentence-9.audio-active'));
  assert.equal(await page.locator('#status').textContent(), 'Speaking…');
  console.log('Loading ring and meter track preload, Play, Pause, Resume, reduced motion, Stop and audio startup');
  console.log('Hiding the tab cancels a held seek during voice setup with either background playback setting.');
  console.log('Returning preserves the 80% voice loader, chapter position and queue.');
  console.log('The track stayed fixed through voice setup, and a click at the original target sought to sentence 10.');
} finally { await browser.close(); }
