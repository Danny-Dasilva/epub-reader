import assert from 'node:assert/strict';
import { mkdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const root = dirname(fileURLToPath(import.meta.url));
const baseline = process.env.NARRATOR_PREPARATION_BASELINE;
const output = process.env.NARRATOR_RUN_OUT;
const shell = 'https://reader.example/';
const epub = await readFile(join(root, '../../../e2e/fixtures/sample.epub'));
if (output) await mkdir(output, { recursive: true });

const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const context = await browser.newContext({ viewport: { width: 320, height: 640 }, serviceWorkers: 'block' });
  await context.addInitScript(() => {
    localStorage.setItem('narrator-web-voice', 'leokani');
    localStorage.setItem('narrator-web-word-highlights', 'on');
    localStorage.setItem('narrator-web-volume', '0');
    window.synthesis = [];
    const Worker = window.Worker;
    window.Worker = class extends Worker {
      constructor(url, options) {
        super(url, options);
        this.leokani = String(url).includes('leokani.worker.js');
      }
      postMessage(message, ...args) {
        if (this.leokani && message.text) window.synthesis.push(message.text);
        return super.postMessage(message, ...args);
      }
    };
  });
  await context.route(`${shell}**`, async route => {
    const file = new URL(route.request().url()).pathname.slice(1) || 'index.html';
    if (file === 'leokani.worker.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `
        let speedPercent;
        self.onmessage = ({ data }) => {
          if (data.next) return self.postMessage({ id: data.id, speedPercent, done: true });
          speedPercent = data.speedPercent;
          const first = data.text.match(/^\\p{L}+/u)[0];
          const timing = { ranges: [{ sourceStart: 0, sourceEnd: first.length, startFrame: 0, endFrame: 21_000 }] };
          const frames = ${!baseline} && first === 'Chapter' && !data.text.includes('Beginning') ? 433_500 : 180_000;
          self.postMessage({ id: data.id, speedPercent, pcm: new Float32Array(frames).fill(0.05), timing });
        };
      ` });
    }
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      const body = baseline
        ? await readFile(join(baseline, file)).catch(() => readFile(join(root, file)))
        : await readFile(join(root, file));
      return route.fulfill({ contentType, body });
    } catch { return route.fulfill({ status: 404 }); }
  });
  const page = await context.newPage();
  await page.goto(shell);
  const id = await page.evaluate(async source => {
    const { fingerprint, saveBook } = await import('/storage.js');
    const bytes = new Uint8Array(source).buffer;
    const id = await fingerprint(bytes);
    await saveBook(id, bytes, { title: 'Test Book for Playwright', author: 'Test Author' }, undefined,
      { chapter: 0, sentence: 2 });
    return id;
  }, [...epub]);
  const bookUrl = `${shell}#book=${id}`;
  const summary = baseline ? '11 ready · 2 not prepared · Audio cache full' : '11 ready · 2 saved';
  const track = page.locator('#chapter-track');
  const checkStopped = async () => {
    await page.waitForFunction(label => document.querySelector('#chapter-queue').textContent === label, summary);
    assert.equal(await page.locator('#chapter-position').textContent(), 'Sentence 3/13 · 15%');
    assert.equal(await page.locator('#chapter-tts').textContent(), baseline ? 'TTS: 11/13 (85%)' : 'TTS: 13/13 (100%)');
    assert.equal(await track.inputValue(), '3');
    assert.ok((await track.getAttribute('aria-valuetext')).includes(summary));
    assert.equal(await page.locator('#play').textContent(), 'Play');
  };
  await page.goto(bookUrl);
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await checkStopped();
  if (output) await page.screenshot({ path: join(output, 'stopped-320.png') });
  const requests = await page.evaluate(() => window.synthesis);
  const sentences = await page.locator('#content .sentence').allTextContents();
  assert.deepEqual(requests, [...sentences.slice(2), ...sentences.slice(0, baseline ? 1 : 2)]);
  const records = await page.evaluate(async ({ id, sentences }) => {
    const { preparedKey } = await import('/prepared-model.js');
    const { readPreparedSpeech } = await import('/storage.js');
    return Promise.all(sentences.map(async text => {
      const chunks = await readPreparedSpeech(id, preparedKey('leokani', text));
      return chunks?.[0]?.pcm.length ?? 0;
    }));
  }, { id, sentences });
  assert.deepEqual(records, [baseline ? 0 : 433_500, baseline ? 0 : 180_000, ...Array(11).fill(180_000)]);
  console.log(`${baseline ? 'BASELINE' : 'PASS'} at sentence 3 of 13, 15%, ${summary}. Stored ${records.filter(Boolean).length} sentences.`);

  if (!baseline) {
    assert.equal(await page.locator('#chapter-saved').textContent(), 'Saved audio: 2/13');
    await page.reload();
    await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
    await checkStopped();
    assert.deepEqual(await page.evaluate(() => window.synthesis), []);
    assert.equal(await page.locator('#chapter-remaining').textContent(), 'Chapter left: ~1m 23s');
    assert.equal(await page.locator('#chapter-time').textContent(), 'Chapter time: ~0:25 / ~1:48');
    await page.locator('#playback-rate').click();
    await page.locator('#playback-speed-menu button[value="0.5"]').click();
    assert.equal(await page.locator('#chapter-remaining').textContent(), 'Chapter left: ~2m 45s');
    assert.equal(await page.locator('#chapter-time').textContent(), 'Chapter time: ~0:51 / ~3:36');
    await page.locator('#playback-rate').click();
    await page.locator('#playback-speed-menu button[value="1"]').click();
    const rect = await track.boundingBox();
    await page.mouse.move(rect.x + rect.width * 2.5 / 13, rect.y + rect.height / 2);
    await page.mouse.down();
    assert.match(await track.getAttribute('aria-valuetext'), /Seek to sentence 3\/13 · TTS Ready.*Sentence 3\/13 · 15%.*2 saved.*TTS: 13\/13/);
    assert.equal(await track.inputValue(), '3');
    if (output) await page.screenshot({ path: join(output, 'held-current-320.png') });
    await page.keyboard.press('Escape');
    await page.mouse.up();
    assert.equal(await track.inputValue(), '3');
    assert.equal(await page.locator('#play').textContent(), 'Play');

    await page.mouse.move(rect.x + rect.width * 0.5 / 13, rect.y + rect.height / 2);
    await page.mouse.down();
    assert.match(await track.getAttribute('aria-valuetext'), /Seek to sentence 1\/13 · Saved audio.*Sentence 3\/13 · 15%.*2 saved.*TTS: 13\/13/);
    assert.equal(await page.locator('#chapter-preview-eta').textContent(), 'After seek · Book left ~2m 50s');
    assert.equal(await track.inputValue(), '3');
    if (output) await page.screenshot({ path: join(output, 'held-backward-320.png') });
    await page.keyboard.press('Escape');
    await page.mouse.up();

    await page.locator('#play').click();
    await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent.includes('2 saved') &&
      document.querySelector('#chapter-position').textContent === 'Sentence 3/13 · 15%' &&
      [...(CSS.highlights.get('narrator-spoken-word') ?? [])].length > 0);
    await page.locator('#play').click();
    await page.waitForFunction(() => document.querySelector('#play').getAttribute('aria-label') === 'Resume');
    if (output) await page.screenshot({ path: join(output, 'paused-saved-320.png') });
    const pausedTrack = await track.boundingBox();
    await page.mouse.move(pausedTrack.x + pausedTrack.width * 0.5 / 13, pausedTrack.y + pausedTrack.height / 2);
    await page.mouse.down();
    assert.match(await track.getAttribute('aria-valuetext'), /Seek to sentence 1\/13 · Saved audio.*Sentence 3\/13 · 15%.*2 saved/);
    await page.mouse.up();
    await page.waitForFunction(() => document.querySelector('#chapter-position').textContent.includes('Sentence 1/13') &&
      [...(CSS.highlights.get('narrator-spoken-word') ?? [])][0]?.toString() === 'Chapter');
    assert.deepEqual(await page.evaluate(() => window.synthesis), []);
    if (output) await page.screenshot({ path: join(output, 'saved-word-320.png') });
    console.log('PASS saved coverage during stopped and paused playback, held backward seek, and word highlight replay without new synthesis');

    await page.evaluate(async bookId => {
      const { savePosition } = await import('/storage.js');
      await savePosition(bookId, 0, 2);
    }, id);
    await page.reload();
    await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
    await checkStopped();
    const beforeEviction = await track.boundingBox();
    const tab = await context.newPage();
    await tab.goto(shell);
    await page.bringToFront();
    await page.mouse.move(beforeEviction.x + beforeEviction.width * 0.5 / 13, beforeEviction.y + beforeEviction.height / 2);
    await page.mouse.down();
    await page.waitForFunction(() => document.querySelector('#chapter-track').getAttribute('aria-valuetext').includes('Saved audio'));
    const heldBounds = await track.boundingBox();
    assert.deepEqual(heldBounds, beforeEviction);
    const activity = page.locator('#chapter-activity');
    const heldActivity = await activity.boundingBox();
    await tab.evaluate(async () => {
      const { saveBook, savePreparedSpeech } = await import('/storage.js');
      const bookId = 'storage-pressure-fixture';
      await saveBook(bookId, new Uint8Array([1]).buffer, { title: 'Capacity fixture', author: '', chapters: [] });
      const pcm = new Float32Array(512 * 1024);
      for (let index = 0; index < 16; index++) {
        const saved = await savePreparedSpeech(bookId, `entry-${index}`, { chunks: [{ pcm, timing: null }], bytes: pcm.byteLength });
        if (!saved) throw new Error('Could not store pressure fixture audio');
      }
    });
    await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '11 ready · 2 prepared earlier' &&
      document.querySelector('#chapter-tts').textContent === 'TTS: 11/13 (85%)');
    assert.equal(await page.locator('#chapter-preview-eta').textContent(), 'After seek · Book left ~2m 28s');
    assert.equal(await page.locator('#chapter-time').textContent(), 'Chapter time: ~0:03 / ~1:26');
    assert.equal(await page.locator('#chapter-remaining').textContent(), 'Chapter left: ~1m 23s');
    assert.match(await track.getAttribute('aria-valuetext'), /Seek to sentence 1\/13 · Passed.*Sentence 3\/13 · 15%.*2 prepared earlier/);
    assert.equal(await track.inputValue(), '3');
    assert.deepEqual(await track.boundingBox(), heldBounds);
    assert.deepEqual(await activity.boundingBox(), heldActivity);
    await activity.evaluate(el => { el.scrollTop = el.scrollHeight; });
    assert.ok(await activity.evaluate(el => el.scrollTop > 0));
    assert.deepEqual(await track.boundingBox(), heldBounds);
    assert.deepEqual(await page.evaluate(() => window.synthesis), []);
    if (output) await page.screenshot({ path: join(output, 'evicted-while-held-320.png') });
    await page.keyboard.press('Escape');
    await page.mouse.up();
    assert.equal(await page.locator('#player-footer').getAttribute('data-seek-held'), null);
    console.log('PASS another tab evicted the saved audio and the held preview, queue, and TTS coverage updated in place');
  }
} finally {
  await browser.close();
}
