import { usePhonon } from './reader-test-controls.mjs';
// Full reader check with a controlled render clock and deterministic alignment.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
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
  await page.route('https://reader.example/vendor/phonon-tts/index.js', route => route.fulfill({
    status: 200, contentType: 'text/javascript', body: `export class PhononTTS {
      static async load() { return { sampleRate: 24000, stream() {
        return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
      } }; }
    }`,
  }));
  await page.route('https://reader.example/alignment-service.js', route => route.fulfill({
    status: 200, contentType: 'text/javascript', body: `export class WordAlignmentClient {
      async prepare() {} async align(text) { if (text === 'Chapter 1: The Beginning') throw new Error('unsupported transcript'); return []; } close() {}
    }`,
  }));
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/vendor/phonon-tts/index.js' || path === '/alignment-service.js') return route.fallback();
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      return route.fulfill({ status: 200, contentType, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  await page.locator('#reader-options > summary').click(); await page.locator('#word-mode').check(); await page.locator('#reader-options > summary').click();
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.scheduled >= 3);
  assert.doesNotMatch(await page.locator('#chapter-track').evaluate(el => el.style.getPropertyValue('--timeline-background')), /--timeline-aligned/,
    'failed or empty alignment must not be shown as aligned');
  assert.equal(await page.locator('#status').textContent(), 'Starting playback…');
  await page.evaluate(() => { window.contexts[0].currentTime = 0.1; });
  await page.waitForTimeout(80);
  assert.equal(await page.locator('#status').textContent(), 'Speaking…');
  await page.evaluate(() => { window.contexts[0].currentTime = 1.1; });
  await page.waitForFunction(() => document.querySelector('#status').textContent.includes('unsupported transcript'));
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0].state === 'suspended');
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  assert.match(await page.locator('#status').textContent(), /unsupported transcript/);
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0].state === 'running');
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  assert.match(await page.locator('#status').textContent(), /unsupported transcript/);
  await page.evaluate(() => { window.contexts[0].currentTime = 2.1; });
  await page.waitForFunction(() => document.querySelector('#status').textContent === 'Speaking…');
  await page.locator('#sentence-1').click();
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  await page.waitForFunction(() => window.contexts[1]?.scheduled >= 1);
  await page.locator('#chapter').selectOption('1');
  assert.equal(await page.locator('#status').textContent(), 'Playback stopped.');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  console.log('Web reader warning, pause and navigation state: passed');
} finally { await browser.close(); }
