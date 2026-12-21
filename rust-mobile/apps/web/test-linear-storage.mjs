// Test initial and saved supplementary chapter selection in disposable IndexedDB.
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
  await page.route('https://reader.example/**', async route => {
    if (new URL(route.request().url()).pathname === '/storage.js') {
      return route.fulfill({ status: 200, contentType: 'text/javascript', body: await readFile(join(root, 'storage.js')) });
    }
    return route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html><title>Storage test</title>' });
  });
  await page.goto('https://reader.example/');
  const result = await page.evaluate(async () => {
    const { saveBook, savePosition, listBooks } = await import('/storage.js');
    const bytes = new Uint8Array([1, 2, 3]);
    const book = { title: 'Fixture', author: 'Test', chapters: [{ linear: false }, { linear: true }] };
    await saveBook('new', bytes, book);
    const initial = (await listBooks()).find(entry => entry.id === 'new').chapter;
    await savePosition('new', 0, 3);
    await saveBook('new', bytes, book);
    const saved = (await listBooks()).find(entry => entry.id === 'new');
    await saveBook('legacy', bytes, { ...book, chapters: [{}] });
    const legacy = (await listBooks()).find(entry => entry.id === 'legacy').chapter;
    return { initial, savedChapter: saved.chapter, savedSentence: saved.sentence, legacy };
  });
  assert.deepEqual(result, { initial: 1, savedChapter: 0, savedSentence: 3, legacy: 0 });
  console.log('Supplementary chapter storage: passed');
} finally { await browser.close(); }
