import { usePhonon } from './reader-test-controls.mjs';
// Exercise legacy library previews and atomic deletion in disposable IndexedDB.
import { chromium } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const output = process.env.NARRATOR_RUN_OUT;
const covered = execFileSync('python3', ['-c', String.raw`
import io, sys, zipfile
output = io.BytesIO()
with zipfile.ZipFile(sys.argv[1]) as source, zipfile.ZipFile(output, 'w') as out:
    for entry in source.infolist():
        content = source.read(entry)
        if entry.filename == 'content.opf':
            content = content.replace(b'href="images/red.png" media-type="image/png"',
                                      b'href="images/red.png" media-type="image/png" properties="cover-image"')
        out.writestr(entry, content)
sys.stdout.buffer.write(output.getvalue())
`, join(root, '../../../e2e/fixtures/sample-image.epub')]);
const id = createHash('sha256').update(covered).digest('hex');
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 } });
  await usePhonon(page);
  await page.addInitScript(() => {
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; window.output = this; }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createGain() { return { gain: { value: 1 }, connect() {}, disconnect() {} }; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { return { connect() {}, stop() {}, start: () => { this.started = true; } }; }
    };
  });
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/seed') return route.fulfill({ contentType: 'text/html', body: '<!doctype html>' });
    if (path === '/vendor/phonon-tts/index.js') return route.fulfill({ contentType: 'text/javascript', body: `
      export class PhononTTS { static async load() { return { sampleRate: 24000,
        stream() { return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(2400); } }; }
      }; } }
    ` });
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      return route.fulfill({ status: 200, contentType, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  const fixture = join(root, '../../../e2e/fixtures/sample.epub');
  await page.goto('https://reader.example/seed');
  await page.evaluate(async ({ id, bytes }) => {
    const db = await new Promise((resolve, reject) => {
      const request = indexedDB.open('narrator-rust-web', 1);
      request.onupgradeneeded = () => {
        request.result.createObjectStore('books', { keyPath: 'id' });
        request.result.createObjectStore('files');
      };
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    await new Promise((resolve, reject) => {
      const tx = db.transaction(['books', 'files'], 'readwrite');
      tx.oncomplete = resolve;
      tx.onerror = () => reject(tx.error);
      tx.objectStore('books').put({ id, title: 'Inline Image Test Book', author: 'Image Test Author',
        chapter: 0, sentence: 2, positionVersion: 1, lastReadAt: 1 });
      tx.objectStore('files').put(new Uint8Array(bytes).buffer, id);
    });
    db.close();
  }, { id, bytes: Array.from(covered) });
  await page.goto('https://reader.example/');
  const card = page.locator(`.book-card[data-book-id="${id}"]`);
  const remove = card.getByRole('button', { name: 'Remove Inline Image Test Book from library' });
  const cover = card.locator('img');
  await page.waitForFunction(id => document.querySelector(`[data-book-id="${id}"] img`)?.naturalWidth > 0, id);
  const progress = await card.locator('.book-progress-label').textContent();
  assert.match(progress, /^[1-9]\d?(?:\.\d+)?% read$/);
  assert.equal(await card.locator('.book-progress-value').evaluate(el => el.style.width), progress.split(' ')[0]);
  assert.match(await cover.getAttribute('src'), /^data:image\/png;base64,/);
  await card.locator('.book-open').focus();
  await page.keyboard.press('Enter');
  await page.locator('#show-library').waitFor();
  assert.match(await page.locator('.sentence.selected').textContent(), /^This is the first sentence before the image/);
  assert.equal(await page.locator('#play').textContent(), 'Play');
  await page.keyboard.press('ArrowDown');
  const movedProgress = parseFloat((await page.locator('#book-position').textContent()).replace('Book: ', ''));
  assert.ok(movedProgress > parseFloat(progress));
  await page.locator('#show-library').click();
  assert.equal(await page.locator(':focus').getAttribute('id'), 'library-heading');
  await page.locator('#player-footer').waitFor({ state: 'hidden' });
  await page.waitForFunction(expected => [...document.querySelectorAll('.book-progress-label')]
    .some(label => label.textContent === `${expected}% read`), movedProgress);
  await page.locator('#file').setInputFiles(fixture);
  await page.locator('#show-library').click();
  const cards = page.locator('.book-card');
  await page.waitForFunction(() => document.querySelectorAll('.book-card').length === 2);
  assert.notEqual(await cards.first().getAttribute('data-book-id'), id);
  assert.equal(await cards.first().locator('img').count(), 0);
  for (const width of [320, 1024]) {
    await page.setViewportSize({ width, height: 640 });
    const bounds = await remove.boundingBox();
    assert.ok(bounds.width >= 44 && bounds.height >= 44);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await page.waitForFunction(id => document.querySelector(`[data-book-id="${id}"] img`)?.naturalWidth > 0, id);
    if (output) {
      await mkdir(output, { recursive: true });
      await page.screenshot({ path: join(output, `library-${width}.png`) });
    }
  }
  await page.setViewportSize({ width: 320, height: 640 });
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  assert.equal(await remove.isVisible(), true);
  await page.evaluate(() => { document.documentElement.style.removeProperty('font-size'); });
  console.log(`PASS version-one library upgrade, cover, ${progress} → ${movedProgress}% read, keyboard restore, newest first, and 320/1024 px bounds with 175% text at 320 px`);
  await card.locator('.book-open').click();
  await page.locator('#content .sentence').last().click();
  await page.waitForFunction(() => window.output?.started);
  await page.evaluate(() => { window.output.currentTime = 10; });
  await page.waitForFunction(() => document.querySelector('#book-position').textContent === 'Book: 100.0%');
  await page.locator('#show-library').click();
  await card.getByText('100% read', { exact: true }).waitFor();
  await card.locator('.book-open').click();
  await page.locator('#show-library').waitFor();
  assert.equal(await page.locator('#book-position').textContent(), 'Book: 100.0%');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  await page.locator('#show-library').click();
  console.log('PASS finished narration persists 100% through return and reopen without restarting audio');
  page.once('dialog', dialog => dialog.dismiss());
  await remove.click();
  assert.equal(await card.count(), 1);
  // If scheduling the second delete throws, the first store must roll back.
  await page.evaluate(() => {
    window.originalStoreDelete = IDBObjectStore.prototype.delete;
    IDBObjectStore.prototype.delete = function (key) {
      if (this.name === 'files') throw new Error('synthetic delete failure');
      return window.originalStoreDelete.call(this, key);
    };
  });
  page.once('dialog', dialog => dialog.accept());
  await remove.click();
  await page.getByRole('status').getByText('Could not remove book:', { exact: false }).waitFor();
  await page.evaluate(() => { IDBObjectStore.prototype.delete = window.originalStoreDelete; });
  const retained = await page.evaluate(async id => {
    const db = await new Promise((resolve, reject) => {
      const req = indexedDB.open('narrator-rust-web'); req.onsuccess = () => resolve(req.result); req.onerror = () => reject(req.error);
    });
    return Promise.all(['books', 'files', 'covers'].map(store => new Promise((resolve, reject) => {
      const req = db.transaction(store).objectStore(store).get(id); req.onsuccess = () => resolve(req.result != null); req.onerror = () => reject(req.error);
    })));
  }, id);
  assert.deepEqual(retained, [true, true, true]);
  page.once('dialog', dialog => dialog.accept());
  await remove.click();
  await card.waitFor({ state: 'detached' });
  const stored = await page.evaluate(async id => {
    const db = await new Promise((resolve, reject) => {
      const req = indexedDB.open('narrator-rust-web'); req.onsuccess = () => resolve(req.result); req.onerror = () => reject(req.error);
    });
    return Promise.all(['books', 'files', 'covers'].map(store => new Promise((resolve, reject) => {
      const req = db.transaction(store).objectStore(store).get(id); req.onsuccess = () => resolve(req.result ?? null); req.onerror = () => reject(req.error);
    })));
  }, id);
  assert.deepEqual(stored, [null, null, null]);
  assert.equal(await cards.count(), 1);
  // The same file can be selected again after removal.
  const coveredInput = { name: 'covered.epub', mimeType: 'application/epub+zip', buffer: covered };
  await page.locator('#file').setInputFiles(coveredInput);
  await page.locator('#show-library').waitFor();
  assert.equal(await page.locator('#content .sentence.selected').getAttribute('id'), 'sentence-0');
  await page.locator('#show-library').click();
  await card.waitFor();
  assert.equal(await card.locator('.book-progress-label').textContent(), '0% read');
  // A delayed file read must not leave the old book removable while another
  // open may replace the worker's search index.
  await page.evaluate(() => {
    window.originalFileRead = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = function () {
      return new Promise((resolve, reject) => { window.finishFileRead = () => window.originalFileRead.call(this).then(resolve, reject); });
    };
  });
  await page.locator('#file').setInputFiles(coveredInput);
  await page.waitForFunction(() => typeof window.finishFileRead === 'function');
  assert.equal(await remove.isDisabled(), true);
  await page.evaluate(() => { File.prototype.arrayBuffer = window.originalFileRead; window.finishFileRead(); });
  await page.locator('#show-library').waitFor();
  // A synchronous file-store failure after metadata is queued must abort both
  // writes, including when replacing an existing file and updating its title.
  const rollback = await page.evaluate(async () => {
    const storage = await import('./storage.js');
    const id = 'atomic-save-test';
    await storage.saveBook(id, new Uint8Array([1, 2, 3]).buffer,
      { title: 'Original', author: 'Test', chapters: [] });
    const originalPut = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function (...args) {
      if (this.name === 'files') throw new Error('synthetic file write failure');
      return originalPut.apply(this, args);
    };
    let failed = false;
    try {
      await storage.saveBook(id, new Uint8Array([9, 9]).buffer,
        { title: 'Changed', author: 'Test', chapters: [] });
    } catch (error) { failed = error.message.includes('synthetic file write failure'); }
    finally { IDBObjectStore.prototype.put = originalPut; }
    // Give any erroneously committed transaction time to finish.
    await new Promise(resolve => setTimeout(resolve, 25));
    const item = (await storage.listBooks()).find(book => book.id === id);
    const bytes = Array.from(new Uint8Array(await storage.readBook(id)));
    await storage.removeBook(id);
    return { failed, title: item?.title, bytes };
  });
  assert.deepEqual(rollback, { failed: true, title: 'Original', bytes: [1, 2, 3] });
  const newRollback = await page.evaluate(async () => {
    const storage = await import('./storage.js');
    const id = 'atomic-new-save-test';
    const originalPut = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function (...args) {
      if (this.name === 'files') throw new Error('synthetic file write failure');
      return originalPut.apply(this, args);
    };
    let failed = false;
    try { await storage.saveBook(id, new Uint8Array([9]).buffer, { title: 'New', author: 'Test', chapters: [] }); }
    catch (error) { failed = error.message.includes('synthetic file write failure'); }
    finally { IDBObjectStore.prototype.put = originalPut; }
    await new Promise(resolve => setTimeout(resolve, 25));
    return { failed, hasMetadata: (await storage.listBooks()).some(book => book.id === id),
      hasFile: (await storage.readBook(id)) != null };
  });
  assert.deepEqual(newRollback, { failed: true, hasMetadata: false, hasFile: false });
  console.log('Web library removal and reimport: passed');
} finally { await browser.close(); }
