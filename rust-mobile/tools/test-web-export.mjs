// Browser integration test for the read-only legacy IndexedDB export.
// Set BENCH_CHROMIUM_PATH when Chromium is outside Playwright's cache.
import assert from 'node:assert/strict';
import { readFile, mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { spawnSync } from 'node:child_process';

const source = await readFile(fileURLToPath(new URL('./export-web-library.js', import.meta.url)), 'utf8');
const browser = await chromium.launch({
  headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}),
});
const directory = await mkdtemp(join(tmpdir(), 'narrator-export-'));
try {
  const page = await browser.newPage();
  await page.route('https://narrator.example/**', route => route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html><title>Local test</title>' }));
  await page.goto('https://narrator.example/');
  await page.evaluate(async () => {
    const compress = async value => new Uint8Array(await new Response(
      new Blob([JSON.stringify(value)]).stream().pipeThrough(new CompressionStream('gzip')),
    ).arrayBuffer());
    const chapters = await compress([{ id: 'chapter', href: 'c.xhtml', title: 'Intro 🐈',
      plainText: 'A 🐈 bold.', content: '<p>A 🐈 <b>bold</b>.</p>',
      sentences: [
        { id: 'chapter-s0', chapterId: 'chapter', text: 'Intro 🐈.', startIndex: 0, endIndex: 9 },
        { id: 's1', chapterId: 'chapter', text: 'A 🐈 bold.', startIndex: 11, endIndex: 21,
          formatting: [{ type: 'bold', startIndex: 5, endIndex: 9 }], blockType: 'paragraph', isBlockStart: true, isBlockEnd: true },
      ], images: [{ id: 'image-1', src: 'data:image/png;base64,AA==', alt: '🖼️', sentenceIndex: 1 }],
    }]);
    const toc = await compress([{ id: 'toc', href: 'c.xhtml', label: 'Start' }]);
    const req = indexedDB.open('narrator-db', 1);
    const db = await new Promise((resolve, reject) => {
      req.onupgradeneeded = () => req.result.createObjectStore('books', { keyPath: 'id' });
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
    await new Promise((resolve, reject) => {
      const tx = db.transaction('books', 'readwrite');
      tx.objectStore('books').put({ id: 'book', metadata: { title: 'Test', author: 'A' }, chaptersCompressed: chapters, tocCompressed: toc, cover: null, addedAt: 1, lastReadAt: 2 });
      tx.oncomplete = resolve;
      tx.onerror = () => reject(tx.error);
    });
    db.close();
    localStorage.setItem('epub-reader-progress', JSON.stringify({ state: { progress: { book: { chapterIndex: 0, sentenceIndex: 1, lastReadAt: 3 } } } }));
    localStorage.setItem('epub-reader-ui', JSON.stringify({ state: { theme: 'sepia', fontSize: 22, autoScroll: false, scrollPosition: 'top' }, version: 0 }));
  });
  const pending = page.waitForEvent('download');
  await page.evaluate(source);
  const download = await pending;
  const output = join(directory, 'library.json');
  await download.saveAs(output);
  const result = JSON.parse(await readFile(output, 'utf8'));
  assert.equal(result.format, 'narrator-web-library');
  assert.equal(result.version, 1);
  assert.equal(result.books[0].chapters[0].sentences[1].text, 'A 🐈 bold.');
  assert.equal(result.progress.book.sentenceIndex, 1);
  assert.deepEqual(result.preferences['epub-reader-ui'], { state: { theme: 'sepia', fontSize: 22, autoScroll: false, scrollPosition: 'top' }, version: 0 });
  assert.equal(result.books[0].toc[0].href, 'c.xhtml');
  // The exporter must leave existing library data intact.
  assert.equal(await page.evaluate(() => localStorage.getItem('epub-reader-progress') !== null), true);
  assert.equal(await page.evaluate(() => JSON.parse(localStorage.getItem('epub-reader-ui')).state.theme), 'sepia');
  // Feed the exact downloaded JSON into the native importer and verify the
  // entire exported schema, including UTF-16 to UTF-8 mapping and progress.
  const native = spawnSync('cargo', ['test', '--manifest-path', 'rust-mobile/Cargo.toml',
    '-p', 'reader-library', '--test', 'web_backup_e2e', '--offline', '--', '--ignored'],
    { env: { ...process.env, NARRATOR_EXPORT_TEST: output }, encoding: 'utf8' });
  if (native.status !== 0) throw new Error(`Native import failed:\n${native.stdout}\n${native.stderr}`);
  console.log('Legacy web export and native book conversion: passed');
} finally {
  await browser.close();
  await rm(directory, { recursive: true, force: true });
}
