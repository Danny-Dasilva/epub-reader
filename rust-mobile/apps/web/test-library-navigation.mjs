import { usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { createHash } from 'node:crypto';
import { mkdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const fixture = join(root, '../../../e2e/fixtures/sample.epub');
const otherFixture = join(root, '../../../e2e/fixtures/sample-image.epub');
const emptyFixture = join(root, '../../crates/reader-library/tests/fixtures/empty-spine.epub');
const hash = async path => createHash('sha256').update(await readFile(path)).digest('hex');
const [id, otherId] = await Promise.all([hash(fixture), hash(otherFixture)]);
const shell = 'https://reader.example/a/';
const urlFor = id => `${shell}#book=${id}`;
const output = process.env.NARRATOR_RUN_OUT;
const browser = await chromium.launch({ headless: true, args: ['--autoplay-policy=no-user-gesture-required'],
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const context = await browser.newContext({ viewport: { width: 320, height: 640 } });
  await usePhonon(context);
  await context.addInitScript(() => {
    const readFile = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = function () {
      if (this.name === 'unavailable.epub') {
        return Promise.reject(new DOMException('The selected file could not be read.', 'NotReadableError'));
      }
      return readFile.call(this);
    };
    const BrowserAudioContext = window.AudioContext;
    window.audioActivations = [];
    window.audioStarts = 0;
    window.spokenTexts = [];
    window.renderedSamples = [];
    window.sampleForSentence = text => Array.from(text).reduce((hash, char) =>
      (hash * 31 + char.codePointAt(0)) >>> 0, 0) / 2 ** 32;
    const copy = AudioBuffer.prototype.copyToChannel;
    AudioBuffer.prototype.copyToChannel = function (data, ...args) {
      window.renderedSamples.push(data[0]);
      return copy.call(this, data, ...args);
    };
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      start.apply(this, args);
      window.audioStarts++;
    };
    window.AudioContext = class extends BrowserAudioContext {
      constructor(options) {
        super(options);
        window.audioActivations.push({ context: this, fromGesture: navigator.userActivation.isActive });
      }
      resume() {
        if (window.blockLinkedAutoplay && this === window.audioActivations[0]?.context) {
          return new Promise(resolve => { window.releaseLinkedAutoplay = resolve; });
        }
        return super.resume();
      }
    };
  });
  await context.route(`${shell}**`, async route => {
    const path = new URL(route.request().url()).pathname.slice('/a/'.length);
    const file = path || 'index.html';
    if (file.includes('..')) return route.abort();
    if (file === 'vendor/phonon-tts/index.js') return route.fulfill({ contentType: 'text/javascript', body: `
      export class PhononTTS { static async load() { return { sampleRate: 24000,
        stream(text, options) {
          if (!options.preparation) window.spokenTexts.push(text);
          return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000).fill(window.sampleForSentence(text)); } };
        }
      }; } }
    ` });
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      return route.fulfill({ contentType, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  const page = await context.newPage();
  const library = page.locator('#library-view');
  const reader = page.locator('#reader-view');
  const importRecovery = page.locator('#import-recovery');
  const importError = page.locator('#import-error');
  const retryImport = page.getByRole('button', { name: 'Try again', exact: true });
  const dismissImport = page.getByRole('button', { name: 'Dismiss', exact: true });
  const card = page.locator(`.book-card[data-book-id="${id}"] .book-open`);
  const otherCard = page.locator(`.book-card[data-book-id="${otherId}"] .book-open`);
  const selected = page.locator('.sentence.selected');
  await page.goto(shell);
  const importButton = page.getByRole('button', { name: 'Open or drop an EPUB' });
  await importButton.focus();
  const [chooser] = await Promise.all([page.waitForEvent('filechooser'), page.keyboard.press('Enter')]);
  await chooser.setFiles(fixture);
  await reader.waitFor();
  assert.equal(page.url(), urlFor(id), 'a completed import must have a durable book URL');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  const savedSentence = await selected.textContent();
  assert.match(savedSentence, /^This is the first sentence/);
  await page.goBack();
  await card.waitFor();
  assert.equal(page.url(), shell);
  assert.equal(await reader.isHidden(), true);
  assert.equal(await page.locator('#player-footer').isHidden(), true);
  assert.equal(await card.getAttribute('href'), `#book=${id}`);
  await page.goForward();
  await reader.waitFor();
  assert.equal(await selected.textContent(), savedSentence);
  assert.equal(await page.locator('#play').textContent(), 'Play');
  await page.reload();
  await reader.waitFor();
  assert.equal(await selected.textContent(), savedSentence);
  assert.equal(page.url(), urlFor(id));

  await page.locator('#show-library').click();
  await card.waitFor();
  assert.equal(page.url(), shell);
  await page.goBack();
  await reader.waitFor();
  assert.equal(await selected.textContent(), savedSentence);
  await page.goForward();
  await library.waitFor();

  const invalidFile = await page.evaluateHandle(() => {
    const data = new DataTransfer();
    data.items.add(new File(['invalid archive'], 'invalid.epub', { type: 'application/epub+zip' }));
    return data;
  });
  await importButton.dispatchEvent('drop', { dataTransfer: invalidFile });
  await importRecovery.waitFor();
  assert.match(await importError.textContent(), /zip|archive/i);
  assert.equal(await library.isVisible(), true);
  assert.equal(page.url(), shell);
  await invalidFile.dispose();
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  for (const control of [retryImport, dismissImport]) {
    const bounds = await control.boundingBox();
    assert.ok(bounds && bounds.width >= 44 && bounds.height >= 44 && bounds.x >= 0 &&
      bounds.x + bounds.width <= 320 && bounds.y + bounds.height <= 640, JSON.stringify(bounds));
  }
  if (output) {
    await mkdir(output, { recursive: true });
    await page.screenshot({ path: join(output, 'library-import-recovery-320.png') });
  }
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  await dismissImport.click();
  await importRecovery.waitFor({ state: 'hidden' });
  assert.equal(await page.evaluate(() => document.activeElement.id), 'drop-book');
  await page.locator('#file').setInputFiles({ name: 'unsupported.txt', mimeType: 'text/plain', buffer: Buffer.from('plain text') });
  await importRecovery.waitFor();
  assert.match(await importError.textContent(), /choose an EPUB file/i);
  const [emptyChooser] = await Promise.all([page.waitForEvent('filechooser'), retryImport.click()]);
  await emptyChooser.setFiles(emptyFixture);
  await importRecovery.waitFor();
  assert.match(await importError.textContent(), /no readable chapters/i);
  assert.equal(await page.locator('.book-card').count(), 1);
  assert.equal(await page.locator('#file').inputValue(), '');
  const [sameFileChooser] = await Promise.all([page.waitForEvent('filechooser'), retryImport.click()]);
  await sameFileChooser.setFiles(emptyFixture);
  await importRecovery.waitFor();
  assert.match(await importError.textContent(), /no readable chapters/i);
  const [cancelledChooser] = await Promise.all([page.waitForEvent('filechooser'), retryImport.click()]);
  await cancelledChooser.setFiles([]);
  await importRecovery.waitFor({ state: 'hidden' });
  assert.equal(page.url(), shell);
  console.log('PASS 320px import error recovery, 44px targets at 175% text, focus restoration, empty spine rejection, same-file retry and cancellation');
  const cdp = await context.newCDPSession(page);
  const { x, y, width, height } = await importButton.boundingBox();
  const drag = { x: x + width / 2, y: y + height / 2, data: { items: [], files: [otherFixture], dragOperationsMask: 1 } };
  await cdp.send('Input.dispatchDragEvent', { ...drag, type: 'dragEnter' });
  await cdp.send('Input.dispatchDragEvent', { ...drag, type: 'dragOver' });
  assert.match(await importButton.getAttribute('class'), /\bdrag-over\b/);
  await cdp.send('Input.dispatchDragEvent', { ...drag, type: 'drop' });
  await cdp.detach();
  await reader.waitFor();
  assert.equal(page.url(), urlFor(otherId));
  assert.equal(await page.locator('#play').textContent(), 'Play');
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent ===
    `${document.querySelector('#chapter-track').max} ready`);
  assert.equal(await page.evaluate(() => window.audioActivations.length), 0);
  console.log('PASS keyboard opens the library file picker, invalid drop stays in the library, and Chromium file drop prepares the chapter without starting audio');
  await page.locator('#show-library').click();
  await otherCard.waitFor();
  const newTab = await context.newPage();
  await newTab.goto(urlFor(id));
  await newTab.locator('#reader-view').waitFor();
  assert.equal(await newTab.locator('.sentence.selected').textContent(), savedSentence);
  await newTab.locator('#show-library').click();
  await newTab.locator('#library-view').waitFor();
  assert.equal(newTab.url(), shell);
  await newTab.close();

  // Hold a real parsed result at the page boundary while leaving its route.
  await page.evaluate(() => {
    const original = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (message, ...args) {
      if (message.type === 'open') {
        const deliver = this.onmessage;
        this.onmessage = event => {
          if (!window.releaseBook && event.data.type === 'opened') {
            this.onmessage = deliver;
            window.releaseBook = () => deliver.call(this, event);
          } else deliver.call(this, event);
        };
      }
      return original.call(this, message, ...args);
    };
  });
  await card.click();
  await page.waitForFunction(() => window.releaseBook);
  assert.equal(page.url(), urlFor(id));
  await page.goBack();
  await card.waitFor();
  await page.evaluate(() => window.releaseBook());
  assert.equal(page.url(), shell);
  assert.equal(await reader.isHidden(), true);
  await otherCard.click();
  await reader.waitFor();
  assert.equal(page.url(), urlFor(otherId));
  await page.locator('#show-search').click();
  await page.locator('#search').fill('pictures');
  await page.locator('#results button').first().waitFor();

  await page.goto(urlFor('f'.repeat(64)));
  await page.locator('#status').getByText('Saved book is missing', { exact: false }).waitFor();
  assert.equal(page.url(), shell);
  assert.equal(await reader.isHidden(), true);
  await card.waitFor();
  console.log('PASS durable EPUB URLs, Back and Forward, reload, second tab, delayed parser cancellation, search after navigation and missing-book recovery');

  assert.equal(await page.locator('#continue-title').textContent(), 'Inline Image Test Book');
  await page.locator('#continue-open').click();
  await reader.waitFor();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  const start = await selected.textContent();
  assert.match(start, /^This is the first sentence before the image/);
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.evaluate(() => window.audioActivations.length), 0);
  await page.goBack();
  await page.locator('#continue-audio').waitFor();
  if (output) {
    await mkdir(output, { recursive: true });
    for (const width of [320, 1024]) {
      await page.setViewportSize({ width, height: 640 });
      await page.screenshot({ path: join(output, `continue-reading-${width}.png`) });
    }
    await page.setViewportSize({ width: 320, height: 640 });
  }

  await page.evaluate(() => { window.releaseBook = undefined; });
  await page.locator('#continue-audio').click();
  await page.waitForFunction(() => window.releaseBook && window.audioActivations.length === 1);
  assert.equal(await page.evaluate(() => window.audioActivations[0].fromGesture), true);
  await page.goBack();
  await page.locator('#continue-audio').waitFor();
  await page.evaluate(() => window.releaseBook());
  await page.waitForFunction(() => window.audioActivations[0].context.state === 'closed');
  assert.equal(await page.evaluate(() => window.spokenTexts.length), 0);

  await page.locator('#continue-audio').click();
  await reader.waitFor();
  await page.waitForFunction(text => window.audioStarts > 0 &&
    window.renderedSamples[0] === Math.fround(window.sampleForSentence(text)), start);
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  assert.deepEqual(await page.evaluate(() => window.audioActivations.map(output => output.fromGesture)), [true, true]);
  await page.goBack();
  await page.locator('#continue-audio').waitFor();
  await page.waitForFunction(() => window.audioActivations[1].context.state === 'closed');
  await page.goForward();
  await reader.waitFor();
  assert.equal(await page.locator('#play').textContent(), 'Play');
  await page.reload();
  await reader.waitFor();
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.evaluate(() => window.audioActivations.length), 0);
  console.log('PASS Continue reading opens quietly, Resume audio uses one gesture-started Web Audio context, Back stops pending and live output, and Forward and reload stay quiet');

  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause' &&
    window.audioActivations[0]?.context.state === 'running' && window.audioStarts > 0);
  await page.locator('#show-search').click();
  await page.locator('#search').fill('pictures');
  await page.locator('#results button').first().waitFor();
  await page.keyboard.press('Escape');
  assert.equal(await page.evaluate(() => window.audioActivations.length), 1);
  assert.equal(await page.evaluate(() => window.audioActivations[0].context.state), 'running');
  await page.locator('#reader-options > summary').click();
  const [readerChooser] = await Promise.all([page.waitForEvent('filechooser'), page.getByRole('button', { name: 'Open EPUB' }).click()]);
  await readerChooser.setFiles({ name: 'unavailable.epub', mimeType: 'application/epub+zip', buffer: Buffer.from('unreadable') });
  await importRecovery.waitFor();
  assert.match(await importError.textContent(), /could not be read/i);
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  assert.equal(await page.evaluate(() => window.audioActivations[0].context.state), 'running');
  await dismissImport.click();
  assert.equal(await page.locator('#reader-options > summary').evaluate(el => el === document.activeElement), true);
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume' &&
    window.audioActivations[0].context.state === 'suspended');
  const beforeRace = await selected.textContent();
  const beforeQueue = await page.locator('#chapter-queue').textContent();
  const readyBefore = Number(beforeQueue.match(/(\d+) ready ahead/)?.[1]);
  assert.ok(readyBefore > 0, beforeQueue);

  await page.evaluate(() => {
    const original = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (message, ...args) {
      if (message.type === 'open' && !window.delayedImport) {
        const deliver = this.onmessage;
        this.onmessage = event => {
          this.onmessage = deliver;
          window.delayedImport = () => deliver.call(this, event);
        };
      }
      return original.call(this, message, ...args);
    };
  });
  await page.locator('#file').setInputFiles(fixture);
  await page.waitForFunction(() => window.delayedImport);
  await page.evaluate(() => {
    document.documentElement.style.fontSize = '175%';
    window.scrollTo(0, 300);
  });
  await page.waitForFunction(() => window.scrollY > 0);
  assert.equal(await page.locator('#opening-book').isVisible(), true);
  assert.ok((await page.locator('#opening-book').boundingBox()).y >= 0);
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  await page.locator('#file').setInputFiles({ name: 'invalid.epub', mimeType: 'application/epub+zip', buffer: Buffer.from('invalid archive') });
  await importRecovery.waitFor();
  assert.match(await importError.textContent(), /zip|archive/i);
  const errorFrame = await importRecovery.boundingBox();
  const chapterTrack = await page.locator('#chapter-track').boundingBox();
  assert.ok(errorFrame && errorFrame.y >= 0 && errorFrame.y + errorFrame.height <= 640, JSON.stringify(errorFrame));
  assert.ok(chapterTrack && chapterTrack.y >= errorFrame.y + errorFrame.height &&
    chapterTrack.y + chapterTrack.height <= 640, JSON.stringify({ errorFrame, chapterTrack }));
  const timeline = await page.locator('#chapter-timeline').boundingBox();
  const queued = await page.locator('#chapter-queue').boundingBox();
  assert.ok(timeline && queued && queued.y >= timeline.y && queued.y >= errorFrame.y + errorFrame.height &&
    queued.y + queued.height <= chapterTrack.y, JSON.stringify({ queued, timeline, chapterTrack, errorFrame }));
  for (const item of await page.locator('#chapter-position, #chapter-eta, .chapter-details-toggle').all()) {
    const bounds = await item.boundingBox();
    assert.ok(bounds && bounds.y >= chapterTrack.y + chapterTrack.height &&
      bounds.y + bounds.height <= timeline.y + timeline.height, JSON.stringify({ text: await item.textContent(), bounds, timeline }));
  }
  const transportTop = (await page.locator('#playback-rate').boundingBox()).y;
  for (const control of await page.locator('.transport > :is(button,select), .transport > #reader-options > summary').all()) {
    const bounds = await control.boundingBox();
    assert.ok(bounds && bounds.width >= 44 && bounds.height >= 44 && bounds.x >= 0 &&
      bounds.x + bounds.width <= 320 && bounds.y === transportTop &&
      bounds.y >= chapterTrack.y + chapterTrack.height && bounds.y + bounds.height <= 640,
    JSON.stringify(bounds));
  }
  assert.equal(await page.locator('#opening-book').isHidden(), true);
  await page.evaluate(() => window.delayedImport());
  assert.equal(page.url(), urlFor(otherId));
  assert.equal(await selected.textContent(), beforeRace);
  const afterQueue = await page.locator('#chapter-queue').textContent();
  const readyAfter = Number(afterQueue.match(/(\d+) ready ahead/)?.[1]);
  assert.ok(readyAfter >= readyBefore, afterQueue);
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  assert.equal(await page.evaluate(() => window.audioActivations[0].context.state), 'suspended');
  if (output) await page.screenshot({ path: join(output, 'reader-import-recovery-320.png') });
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  await page.locator('#show-search').click();
  await page.locator('#search').fill('pictures');
  await page.locator('#results button').first().waitFor();
  await page.getByRole('button', { name: 'Close search' }).click();
  const [workingChooser] = await Promise.all([page.waitForEvent('filechooser'), retryImport.click()]);
  await workingChooser.setFiles(fixture);
  await page.waitForURL(urlFor(id));
  await page.waitForFunction(() => window.audioActivations[0].context.state === 'closed');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  console.log(`PASS read and parse failures preserved live audio, selection, URL, search and paused readiness (${readyBefore} → ${readyAfter} ready ahead); valid retry closed the old audio`);

  const linked = await context.newPage();
  const savedUrl = urlFor(id);
  const linkedUrl = `${savedUrl}&chapter=2&sentence=2`;
  await linked.goto(savedUrl);
  await linked.locator('#reader-view').waitFor();
  assert.equal(await linked.locator('.sentence.selected').textContent(), savedSentence);
  await linked.goto(linkedUrl);
  await linked.waitForFunction(() => document.querySelector('#chapter').value === '2', null, { timeout: 5000 });
  const linkedSentence = await linked.locator('.sentence.selected').textContent();
  assert.equal(await linked.locator('#chapter-track').inputValue(), '3');
  assert.equal(await linked.locator('#play').textContent(), 'Play');
  assert.equal(linked.url(), linkedUrl);
  await linked.reload();
  await linked.locator('#reader-view').waitFor();
  assert.equal(await linked.locator('.sentence.selected').textContent(), linkedSentence);
  await linked.goBack();
  await linked.waitForFunction(() => !document.querySelector('#reader-view').hidden && document.querySelector('#chapter').value === '2');
  assert.equal(linked.url(), savedUrl);
  assert.equal(await linked.locator('.sentence.selected').textContent(), linkedSentence, 'the target becomes the saved position');
  for (const suffix of ['&chapter=2', '&chapter=0&sentence=5000', '&chapter=0&sentence=2.5']) {
    const invalid = await context.newPage();
    await invalid.goto(`${savedUrl}${suffix}`);
    await invalid.locator('#reader-view').waitFor();
    assert.equal(await invalid.locator('#chapter').inputValue(), '2');
    assert.equal(await invalid.locator('.sentence.selected').textContent(), linkedSentence);
    assert.equal(await invalid.locator('#play').textContent(), 'Play');
    await invalid.close();
  }
  console.log('PASS a linked chapter and sentence override the bookmark, persist through reload and fall back safely when invalid');

  const openingTab = await context.newPage();
  await openingTab.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (message, ...args) {
      if (message.type === 'open') {
        const deliver = this.onmessage;
        this.onmessage = event => {
          if (event.data.type !== 'opened') return deliver.call(this, event);
          this.onmessage = deliver;
          window.commitDelayedOpen = () => deliver.call(this, event);
        };
      }
      return post.call(this, message, ...args);
    };
  });
  await openingTab.goto(savedUrl);
  await openingTab.waitForFunction(() => window.commitDelayedOpen);
  await linked.locator('#chapter').selectOption('1');
  await linked.locator('#content').focus();
  await linked.keyboard.press('ArrowDown');
  const latestSentence = await linked.locator('.sentence.selected').textContent();
  const latestTrack = await linked.locator('#chapter-track').inputValue();
  const latestProgress = await linked.locator('#chapter-position').textContent();
  assert.equal(latestTrack, '2');
  assert.notEqual(latestSentence, linkedSentence);
  await linked.waitForFunction(async id => {
    const { readBookEntry } = await import('./storage.js');
    const saved = await readBookEntry(id);
    return saved?.chapter === 1 && saved.sentence === 1;
  }, id);
  await openingTab.evaluate(() => window.commitDelayedOpen());
  await openingTab.locator('.sentence.selected').waitFor();
  assert.equal(await openingTab.locator('#chapter').inputValue(), '1');
  assert.equal(await openingTab.locator('.sentence.selected').textContent(), latestSentence);
  assert.equal(await openingTab.locator('#chapter-track').inputValue(), latestTrack);
  assert.equal(await openingTab.locator('#chapter-position').textContent(), latestProgress);
  assert.equal(await openingTab.locator('#play').textContent(), 'Play');
  await openingTab.locator('#play').click();
  await openingTab.waitForFunction(text => window.audioStarts > 0 &&
    window.renderedSamples[0] === Math.fround(window.sampleForSentence(text)), latestSentence);
  await openingTab.evaluate(() => { window.commitDelayedOpen = undefined; });
  await openingTab.goto(linkedUrl);
  await openingTab.waitForFunction(() => window.commitDelayedOpen);
  await linked.locator('#chapter').selectOption('0');
  await linked.waitForFunction(async id => {
    const { readBookEntry } = await import('./storage.js');
    return (await readBookEntry(id))?.chapter === 0;
  }, id);
  await openingTab.evaluate(() => window.commitDelayedOpen());
  await openingTab.locator('.sentence.selected').waitFor();
  assert.equal(await openingTab.locator('.sentence.selected').textContent(), linkedSentence);
  assert.equal(await openingTab.locator('#play').textContent(), 'Play');
  assert.equal(await openingTab.evaluate(async id => {
    const { readBookEntry } = await import('./storage.js');
    return (await readBookEntry(id)).chapter;
  }, id), 0, 'a newer saved bookmark survives loading an explicit link');
  await openingTab.close();
  console.log('PASS a delayed open uses the latest cross-tab bookmark for the track and first audio, and an explicit link still shows its target');

  const auto = await context.newPage();
  await auto.goto(`${linkedUrl}&autoplay=true`);
  await auto.waitForFunction(text => window.audioStarts > 0 &&
    window.renderedSamples[0] === Math.fround(window.sampleForSentence(text)), linkedSentence, { timeout: 7000 });
  assert.equal(await auto.locator('.sentence.selected').textContent(), linkedSentence);
  assert.equal(await auto.locator('#chapter-track').inputValue(), '3');
  assert.equal(await auto.locator('#play').textContent(), 'Pause');
  await auto.locator('#play').click();
  await auto.waitForFunction(() => window.audioActivations[0].context.state === 'suspended');
  await auto.waitForTimeout(650);
  assert.equal(await auto.locator('#play').textContent(), 'Resume');
  assert.equal(await auto.evaluate(() => window.audioActivations.length), 1);
  await auto.close();

  const blocked = await context.newPage();
  await blocked.addInitScript(() => { window.blockLinkedAutoplay = true; });
  await blocked.goto(`${linkedUrl}&autoplay=true`);
  await blocked.getByText('Press Play to start narration.', { exact: true }).waitFor({ timeout: 7000 });
  assert.equal(await blocked.locator('.sentence.selected').textContent(), linkedSentence);
  assert.equal(await blocked.locator('#chapter-track').inputValue(), '3');
  assert.equal(await blocked.locator('#play').textContent(), 'Play');
  assert.deepEqual(await blocked.evaluate(() => window.audioActivations.map(({context}) => context.state)), ['closed']);
  assert.equal(await blocked.evaluate(() => window.audioStarts), 0);
  await blocked.locator('#play').click();
  await blocked.waitForFunction(() => window.audioStarts > 0);
  assert.equal(await blocked.evaluate(() => window.audioActivations.at(-1).fromGesture), true);
  assert.equal(await blocked.locator('.sentence.selected').textContent(), linkedSentence);
  await blocked.close();
  console.log('PASS linked autoplay starts once at the requested sentence, stays paused, and recovers from browser autoplay restrictions');

  const leaving = await context.newPage();
  await leaving.addInitScript(() => { window.blockLinkedAutoplay = true; });
  await leaving.goto(savedUrl);
  await leaving.locator('#reader-view').waitFor();
  await leaving.goto(`${linkedUrl}&autoplay=true`);
  await leaving.waitForFunction(() => window.releaseLinkedAutoplay);
  await leaving.goBack();
  await leaving.locator('#reader-view').waitFor();
  await leaving.evaluate(() => window.releaseLinkedAutoplay());
  await leaving.waitForFunction(() => window.audioActivations[0].context.state === 'closed');
  assert.equal(await leaving.locator('#play').textContent(), 'Play');
  assert.equal(await leaving.evaluate(() => window.audioStarts), 0);
  await leaving.close();
  console.log('PASS Back abandons an autoplay attempt and late permission cannot start audio');

  const recent = await context.newPage();
  await recent.goto(shell);
  const stamp = recent.locator('#continue-last-read');
  const timestamp = await recent.evaluate(async () => {
    const { listBooks } = await import('./storage.js');
    return (await listBooks())[0].lastReadAt;
  });
  for (const [offset, expected] of [[0, 'Just now'], [60_000, '1 minute ago'], [14 * 86_400_000, '2 weeks ago']]) {
    await recent.clock.setFixedTime(new Date(timestamp + offset));
    await recent.reload();
    await stamp.waitFor({ timeout: 5000 });
    assert.equal(await stamp.textContent(), expected);
    assert.equal(await stamp.getAttribute('datetime'), new Date(timestamp).toISOString());
    const bounds = await stamp.boundingBox();
    assert.ok(bounds && bounds.x >= 0 && bounds.x + bounds.width <= 320);
  }
  await recent.close();
  console.log('PASS latest read date uses the saved timestamp and the original relative labels at 320px');
} finally { await browser.close(); }
