import { stopPlayback, usePhonon } from './reader-test-controls.mjs';
import assert from 'node:assert/strict';
import { mkdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const root = dirname(fileURLToPath(import.meta.url));
const shell = 'https://reader.example/';
const fixture = join(root, '../../../e2e/fixtures/sample.epub');
const output = process.env.NARRATOR_RUN_OUT;
if (output) await mkdir(output, { recursive: true });
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });

try {
  const context = await browser.newContext({ serviceWorkers: 'block' });
  await usePhonon(context);
  await context.addInitScript(() => {
    window.synthesis = [];
    window.alignments = [];
    const Worker = window.Worker;
    window.Worker = class extends Worker {
      constructor(url, options) {
        super(url, options);
        this.leokani = String(url).includes('leokani.worker.js');
      }
      postMessage(data, ...args) {
        if (this.leokani && data.text) window.synthesis.push(data);
        return super.postMessage(data, ...args);
      }
    };
  });
  await context.route(`${shell}**`, async route => {
    const file = new URL(route.request().url()).pathname.slice(1) || 'index.html';
    if (file === 'vendor/phonon-tts/index.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `
        export class PhononTTS {
          static async load() { return { sampleRate: 24000, stream(text) {
            window.synthesis.push(text);
            return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(192000).fill(0.01); } };
          } }; }
        }
      ` });
    }
    if (file === 'leokani.worker.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `
        let speedPercent;
        self.onmessage = ({ data }) => {
          if (data.next) return self.postMessage({ id: data.id, speedPercent, done: true });
          speedPercent = data.speedPercent;
          const firstWord = data.text.split(' ', 1)[0];
          const timing = { ranges: [{ sourceStart: 0, sourceEnd: firstWord.length, startFrame: 0, endFrame: 21000 }] };
          self.postMessage({ id: data.id, speedPercent, pcm: new Float32Array(24000).fill(0.05), timing });
        };
      ` });
    }
    if (file === 'alignment-service.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `
        export class WordAlignmentClient {
          async align(text, pcm) {
            window.alignments.push(text);
            const firstWord = text.split(' ', 1)[0];
            return [{ sourceStart: 0, sourceEnd: new TextEncoder().encode(firstWord).length,
              startFrame: 0, endFrame: pcm.length - 2000 }];
          }
          close() {}
        }
      ` });
    }
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      await route.fulfill({ contentType, body: await readFile(join(root, file)) });
    } catch { await route.fulfill({ status: 404 }); }
  });

  const page = await context.newPage();
  const ready = target => target.waitForFunction(() => document.querySelector('#chapter-tts').textContent.includes('13/13'));
  await page.goto(shell);
  await page.locator('#file').setInputFiles(fixture);
  await ready(page);
  assert.equal(await page.evaluate(() => window.synthesis.length), 13);
  const bookUrl = page.url();
  await page.locator('#reader-options > summary').click();
  await page.locator('#word-mode').check();
  const aligned = target => target.waitForFunction(() => document.querySelector('#chapter-aligned').textContent.includes('13/13'));
  await aligned(page);
  assert.equal(await page.evaluate(() => window.alignments.length), 13);
  await page.close();

  const reopened = await context.newPage();
  await reopened.goto(bookUrl);
  await ready(reopened);
  assert.deepEqual(await reopened.evaluate(() => window.synthesis), [], 'reopening should restore completed audio without synthesis');
  console.log('PASS reopening restored all 13 prepared sentences without synthesis');
  await aligned(reopened);
  assert.equal(await reopened.evaluate(() => window.alignments.length), 0, 'reopening should restore acoustic word timings');
  await reopened.locator('#play').click();
  await reopened.waitForFunction(() => [...(CSS.highlights.get('narrator-spoken-word') ?? [])][0]?.toString() === 'Chapter');
  assert.equal(await reopened.evaluate(() => window.alignments.length), 0, 'playback should reuse restored acoustic word timings');
  await stopPlayback(reopened);
  console.log('PASS reopening restored all 13 acoustic word timings and highlighted speech without realignment');

  const savedReplay = await context.newPage();
  await savedReplay.setViewportSize({ width: 320, height: 640 });
  await savedReplay.goto(`${bookUrl}&chapter=0&sentence=2`);
  await ready(savedReplay);
  await aligned(savedReplay);
  await savedReplay.waitForFunction(() => document.querySelector('#chapter-queue').textContent.includes('saved'));
  const savedTrack = savedReplay.locator('#chapter-track');
  const savedBounds = await savedTrack.boundingBox();
  const savedX = savedBounds.x + (savedBounds.width * 0.5) / 13;
  const savedY = savedBounds.y + savedBounds.height / 2;
  const savedPosition = await savedReplay.locator('#chapter-position').textContent();
  const queueBeforeSeek = await savedReplay.locator('#chapter-queue').textContent();
  assert.match(savedPosition, /3\/13 · 15%/);
  await savedReplay.mouse.move(savedX, savedY);
  assert.equal(await savedReplay.locator('#chapter-hover').textContent(), 'Passed · 1/13');
  await savedReplay.mouse.down();
  assert.equal(await savedReplay.locator('#chapter-preview-state').textContent(), 'Saved audio, ASR Ready');
  assert.match(await savedTrack.getAttribute('aria-valuetext'), /Saved audio, ASR Ready/);
  assert.equal(await savedReplay.locator('#chapter-position').textContent(), savedPosition);
  assert.equal(await savedReplay.locator('#chapter-queue').textContent(), queueBeforeSeek);
  assert.equal(await savedTrack.inputValue(), '3');
  if (output) await savedReplay.screenshot({ path: join(output, 'saved-asr-seek-320.png') });
  await savedReplay.keyboard.press('Escape');
  await savedReplay.mouse.up();
  assert.equal(await savedReplay.locator('#chapter-position').textContent(), savedPosition);
  assert.equal(await savedReplay.locator('#play').getAttribute('aria-label'), 'Play');
  await savedReplay.mouse.move(savedX, savedY);
  await savedReplay.mouse.down();
  await savedReplay.mouse.up();
  await savedReplay.waitForFunction(() => [...(CSS.highlights.get('narrator-spoken-word') ?? [])][0]?.toString() === 'Chapter');
  assert.deepEqual(await savedReplay.evaluate(() => [window.synthesis.length, window.alignments.length]), [0, 0]);
  await savedReplay.close();
  console.log(`PASS disk-only acoustic seek kept ${savedPosition} and ${queueBeforeSeek}; cancel preserved the playhead and release replayed the saved word timing`);

  const settings = reopened.locator('#reader-options > summary');
  if (!await settings.evaluate(element => element.parentElement.open)) await settings.click();
  await reopened.locator('#voice').selectOption('leokani');
  await reopened.locator('#word-mode').check();
  await reopened.waitForFunction(() => window.synthesis.filter(item => item.speedPercent === 100).length === 13 &&
    document.querySelector('#chapter-tts').textContent.includes('13/13'));
  await reopened.locator('#generation-rate').selectOption('150');
  await reopened.waitForFunction(() => window.synthesis.filter(item => item.speedPercent === 150).length === 13 &&
    document.querySelector('#chapter-tts').textContent.includes('13/13'));
  await reopened.close();

  const timedReplay = await context.newPage();
  await timedReplay.goto(bookUrl);
  await ready(timedReplay);
  await timedReplay.locator('#play').click();
  await timedReplay.waitForFunction(() => [...(CSS.highlights.get('narrator-spoken-word') ?? [])][0]?.toString() === 'Chapter');
  assert.deepEqual(await timedReplay.evaluate(() => window.synthesis), []);
  await stopPlayback(timedReplay);
  console.log('PASS stored model timings drive the first word highlight at the restored generation speed');

  const id = new URLSearchParams(new URL(bookUrl).hash.slice(1)).get('book');
  const fullCacheReplay = await timedReplay.evaluate(async id => {
    const { SpeechPlayer } = await import('/speech.js');
    const { SentenceAudioCache } = await import('/sentence-audio-cache.js');
    const { readPreparedSpeech, savePreparedSpeech } = await import('/storage.js');
    const player = new SpeechPlayer(() => {}, {}, { bookId: () => id, read: readPreparedSpeech, save: savePreparedSpeech });
    player.setGenerationSpeed(150, 'leokani');
    player.prepared = new SentenceAudioCache(128 * 1024, 1);
    player.prepared.put('older', [{ pcm: new Float32Array(30000) }], player.prepared.epoch);
    const text = document.querySelector('#sentence-0').textContent;
    const before = window.synthesis.length;
    let played = false;
    await player.play([{ chapter: 0, start: 0, text }], undefined, null, 'leokani', {
      onPrepared: () => { played = true; player.stop(); },
    });
    return { played, reused: window.synthesis.length === before, evicted: player.prepared.get('older') === null };
  }, id);
  assert.deepEqual(fullCacheReplay, { played: true, reused: true, evicted: true });
  console.log('PASS foreground replay restores a disk sentence when the in-memory cache is full');

  const hoverReplay = await context.newPage();
  await hoverReplay.goto(`${bookUrl}&chapter=0&sentence=2`);
  const track = hoverReplay.locator('#chapter-track');
  await hoverReplay.waitForFunction(() => document.querySelector('#chapter-position').textContent.includes('15%'));
  await ready(hoverReplay);
  const bounds = await track.boundingBox();
  const pastX = bounds.x + bounds.width * 1.5 / 13;
  const trackY = bounds.y + bounds.height / 2;
  const committed = await track.getAttribute('aria-valuetext');
  await hoverReplay.mouse.move(pastX, trackY);
  assert.equal(await hoverReplay.locator('#chapter-hover').textContent(), 'Passed · 2/13');
  assert.equal(await track.getAttribute('aria-valuetext'), committed);

  await hoverReplay.mouse.down();
  assert.match(await hoverReplay.locator('#chapter-preview-state').textContent(), /^(TTS Ready|ASR Ready|Saved audio)$/);
  await hoverReplay.keyboard.press('Escape');
  await hoverReplay.mouse.up();
  assert.equal(await track.getAttribute('aria-valuetext'), committed);
  assert.equal(await hoverReplay.locator('#play').getAttribute('aria-label'), 'Play');
  console.log('PASS passed hover and held backward seek show their respective states at the same position');
  await hoverReplay.close();

  const storage = await timedReplay.evaluate(async id => {
    const { readPreparedSpeech, readPreparedSpeechEntry, removeBook, savePreparedSpeech } = await import('/storage.js');
    const speechEntry = (sample, endFrame) => {
      const pcm = new Float32Array(4000).fill(sample);
      const asr = endFrame ? [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame }] : undefined;
      return { chunks: [{ pcm }], bytes: pcm.byteLength + (asr ? JSON.stringify(asr).length * 2 : 0), asr };
    };
    await savePreparedSpeech(id, 'competing-alignment', speechEntry(0, 0));
    const competitors = [speechEntry(0.125, 2000), speechEntry(0.25, 3000)];
    const winners = await Promise.all(competitors.map(entry => savePreparedSpeech(id, 'competing-alignment', entry)));
    const paired = await readPreparedSpeechEntry(id, 'competing-alignment');
    const winner = competitors[winners.indexOf(true)];
    const exactPair = winners.filter(Boolean).length === 1 &&
      paired.chunks[0].pcm[0] === winner.chunks[0].pcm[0] && paired.asr[0].endFrame === winner.asr[0].endFrame;
    const protectedAlignment = !await savePreparedSpeech(id, 'competing-alignment', speechEntry(0, 0));
    const pcm = new Float32Array(512 * 1024);
    const entry = { chunks: [{ pcm, timing: null }], bytes: pcm.byteLength };
    for (let n = 0; n < 18; n++) await savePreparedSpeech(id, `test-${n}`, entry);
    const evicted = await readPreparedSpeech(id, 'test-1') === null;
    const latest = (await readPreparedSpeech(id, 'test-17'))?.[0].pcm.byteLength;
    const savedEarlier = await savePreparedSpeech(id, 'earlier', entry, { evict: false });
    const protectedOldest = (await readPreparedSpeech(id, 'test-2'))?.[0].pcm.byteLength;
    const earlierMissing = await readPreparedSpeech(id, 'earlier') === null;
    await removeBook(id);
    // A closed or replaced tab could still finish a write after removal.
    await savePreparedSpeech(id, 'late', entry);
    return { exactPair, protectedAlignment, evicted, latest, savedEarlier, protectedOldest, earlierMissing,
      deleted: await readPreparedSpeech(id, 'test-17') === null,
      ignoredLateWrite: await readPreparedSpeech(id, 'late') === null };
  }, id);
  assert.deepEqual(storage, { exactPair: true, protectedAlignment: true, evicted: true, latest: 2 * 1024 * 1024, savedEarlier: false,
    protectedOldest: 2 * 1024 * 1024, earlierMissing: true, deleted: true, ignoredLateWrite: true });
  console.log('PASS the 32 MiB cache rotates forward writes, keeps existing audio when earlier writes run out of space, and fences removed books');
  console.log('PASS competing refinements keep their PCM paired with one set of timings and reject a later bare PCM write');
} finally {
  await browser.close();
}
