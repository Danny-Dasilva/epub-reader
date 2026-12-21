import { stopPlayback, usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await usePhonon(page);
  await page.route('https://reader.example/**', async route => {
    const url = new URL(route.request().url());
    const path = url.pathname === '/' ? 'index.html' : url.pathname.slice(1);
    if (path.includes('..')) return route.abort();
    try {
      const body = await readFile(join(root, path));
      const type = path.endsWith('.wasm') ? 'application/wasm' : path.endsWith('.js') ? 'text/javascript' : 'text/html';
      await route.fulfill({ status: 200, contentType: type, body });
    } catch { await route.fulfill({ status: 404 }); }
  });
  // Isolate reader selection/progress behavior from speech quality and model
  // downloads. Real Phonon synthesis has a separate test-speech.mjs test.
  await page.route('https://reader.example/vendor/phonon-tts/index.js', route => route.fulfill({
    status: 200, contentType: 'text/javascript', body: `
      export class PhononTTS { static async load() { await new Promise(resolve => setTimeout(resolve, 250)); return { sampleRate: 24000,
        stream(text, { preparation = false, signal } = {}) { return {
          cancel() {}, async *[Symbol.asyncIterator]() {
            if (preparation) {
              if (!signal.aborted) await new Promise(resolve => signal.addEventListener('abort', resolve, { once: true }));
              return;
            }
            (window.mockSpoken ??= []).push(text);
            yield new Float32Array(72000);
          }
        }; }
      }; } }
    `,
  }));
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#chapter').disabled, null, { timeout: 30_000 });
  assert.ok(await page.locator('#content p').count() > 0);
  assert.equal(await page.locator('#content span[style*="font-weight: bold"]').first().textContent(), 'bold text');
  assert.equal(await page.locator('#content span[style*="font-style: italic"]').first().textContent(), 'italic text');
  // The model can finish loading while a requested suspend is still pending.
  await page.evaluate(() => {
    window.originalSuspend = AudioContext.prototype.suspend;
    window.originalResume = AudioContext.prototype.resume;
    window.initialResumeCount = 0;
    AudioContext.prototype.resume = async function () {
      await window.originalResume.call(this);
      window.initialResumeCount++;
    };
    AudioContext.prototype.suspend = async function () {
      await new Promise(resolve => setTimeout(resolve, 500));
      return window.originalSuspend.call(this);
    };
  });
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  await page.locator('#play').click();
  await page.waitForFunction(() => window.mockSpoken?.length > 0);
  assert.equal(await page.locator('#status').textContent(), 'Paused.');
  await page.locator('#play').click();
  await page.waitForFunction(() => window.initialResumeCount === 2);
  await page.evaluate(() => {
    AudioContext.prototype.suspend = window.originalSuspend;
    AudioContext.prototype.resume = window.originalResume;
  });
  await page.waitForFunction(() => window.mockSpoken?.length >= 2);
  const narrated = await page.evaluate(() => window.mockSpoken.slice(0, 2));
  assert.deepEqual(narrated, ['Chapter 1.', 'Chapter 1: The Beginning']);
  await page.waitForFunction(() => document.querySelector('#sentence-1')?.classList.contains('selected'));
  // Delay a real AudioContext suspension to exercise rapid user actions rather
  // than assuming promise completion follows button clicks immediately.
  await page.evaluate(() => {
    const suspend = AudioContext.prototype.suspend;
    const resume = AudioContext.prototype.resume;
    window.controlEvents = [];
    AudioContext.prototype.suspend = async function () {
      window.controlEvents.push('suspend-start');
      await new Promise(resolve => setTimeout(resolve, 200));
      await suspend.call(this);
      window.controlEvents.push('suspend-done');
    };
    AudioContext.prototype.resume = async function () {
      window.controlEvents.push('resume-start');
      await resume.call(this);
      window.controlEvents.push('resume-done');
    };
  });
  await page.locator('#play').click();
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  await page.locator('#play').click();
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  await page.waitForFunction(() => window.controlEvents.includes('resume-done'));
  assert.deepEqual(await page.evaluate(() => window.controlEvents),
    ['suspend-start', 'suspend-done', 'resume-start', 'resume-done']);
  await page.locator('#play').click();
  await stopPlayback(page);
  await page.waitForTimeout(300);
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.locator('#status').textContent(), 'Playback stopped.');
  await page.locator('#show-search').click();
  await page.locator('#search').fill('chapter');
  await page.locator('#results button').first().waitFor({ timeout: 10_000 });
  assert.ok(new Set(await page.locator('#results .search-result-chapter').allTextContents()).size >= 2);
  await page.locator('#search').fill('elephants dancing');
  const crossChapterMatch = page.locator('#results button').filter({ hasText: 'elephants dancing' });
  await crossChapterMatch.first().waitFor();
  assert.match(await crossChapterMatch.first().locator('.search-result-chapter').textContent(), /Chapter 2|The Middle/i);
  await crossChapterMatch.first().click();
  assert.equal(await page.locator('#book-search').isHidden(), true);
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  assert.match(await page.locator('.sentence.selected').textContent(), /elephants dancing/i);
  await page.waitForFunction(async () => (await (await import('./storage.js')).listBooks()).length === 1);
  const savedId = await page.evaluate(async () => (await (await import('./storage.js')).listBooks())[0].id);
  const savedCard = page.locator(`.book-card[data-book-id="${savedId}"] .book-open`);
  await page.locator('#sentence-2').click();
  const readingSize = () => page.locator('#content').evaluate(content => Number.parseFloat(getComputedStyle(content).fontSize));
  const initialReadingSize = await readingSize();
  await page.locator('#reader-options > summary').click();
  await page.locator('#theme').selectOption('sepia');
  await page.locator('#larger').click();
  const largerReadingSize = await readingSize();
  assert.equal(largerReadingSize, initialReadingSize + 1);
  await page.locator('#reader-options > summary').click();
  await page.waitForFunction(async id => {
    const db = await new Promise((resolve, reject) => {
      const request = indexedDB.open('narrator-rust-web');
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    try {
      return await new Promise(resolve => {
        const get = db.transaction('books').objectStore('books').get(id);
        get.onsuccess = () => resolve(get.result?.chapter === 1 && get.result?.sentence === 2);
        get.onerror = () => resolve(false);
      });
    } finally { db.close(); }
  }, savedId);
  await page.reload();
  await page.locator('#reader-view').waitFor();
  assert.equal(await page.locator('#theme').inputValue(), 'sepia');
  assert.equal(await readingSize(), largerReadingSize);
  assert.ok(page.url().endsWith(`#book=${savedId}`));
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  assert.equal(await page.locator('#content .sentence.selected').getAttribute('id'), 'sentence-2');
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample-image.epub'));
  await page.locator('#content img[alt="A red square"]').waitFor({ timeout: 30_000 });
  assert.ok((await page.locator('#content img').getAttribute('src')).startsWith('data:image/png;base64,'));
  await page.locator('#show-library').click();
  await page.waitForFunction(() => document.querySelectorAll('#library .book-card').length === 2);
  // A slow file read must not override a later saved-book selection.
  await page.evaluate(() => {
    const originalRead = File.prototype.arrayBuffer;
    const originalPost = Worker.prototype.postMessage;
    window.workerOpens = 0;
    Worker.prototype.postMessage = function (message, ...rest) {
      if (message.type === 'open') window.workerOpens++;
      return originalPost.call(this, message, ...rest);
    };
    File.prototype.arrayBuffer = async function () {
      if (this.name === 'slow.epub') {
        window.slowReadStarted = true;
        await new Promise(resolve => { window.releaseSlowRead = resolve; });
      }
      const bytes = await originalRead.call(this);
      if (this.name === 'slow.epub') window.slowReadDone = true;
      return bytes;
    };
  });
  await page.locator('#file').setInputFiles({
    name: 'slow.epub', mimeType: 'application/epub+zip',
    buffer: await readFile(join(root, '../../../e2e/fixtures/sample-image.epub')),
  });
  await page.waitForFunction(() => window.slowReadStarted);
  await savedCard.click();
  await page.waitForFunction(() => window.workerOpens === 1 && document.querySelector('#chapter').value === '1');
  assert.equal(await page.locator('#content .sentence.selected').getAttribute('id'), 'sentence-2');
  await page.evaluate(() => window.releaseSlowRead());
  await page.waitForFunction(() => window.slowReadDone);
  await page.waitForTimeout(300);
  assert.equal(await page.evaluate(() => window.workerOpens), 1);
  assert.equal(await page.locator('#chapter').inputValue(), '1');

  // A delayed worker response must not repopulate cleared search results.
  await page.evaluate(() => {
    const originalPost = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (message, ...rest) {
      if (message.type === 'search') {
        this.addEventListener('message', event => {
          if (event.data.type === 'results' && event.data.query === message.query) window.staleSearchArrived = true;
        }, { once: true });
        window.releaseSearch = () => originalPost.call(this, message, ...rest);
        return;
      }
      return originalPost.call(this, message, ...rest);
    };
  });
  await page.locator('#show-search').click();
  await page.locator('#search').fill('chapter');
  await page.waitForFunction(() => window.releaseSearch);
  await page.getByRole('button', { name: 'Close search' }).click();
  assert.equal(await page.locator('#book-search').isHidden(), true);
  assert.equal(await page.evaluate(() => document.activeElement.id), 'show-search');
  await page.evaluate(() => window.releaseSearch());
  await page.waitForFunction(() => window.staleSearchArrived);
  assert.equal(await page.locator('#results button').count(), 0);
  console.log('WebAssembly reader import and search: passed');
} finally { await browser.close(); }
