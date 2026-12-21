// Real WASM import and saved-position integration for EPUB linear="no".
import { chromium } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const temp = await mkdtemp(join(tmpdir(), 'narrator-linear-reader-'));
const fixture = join(temp, 'linear.epub');
const build = String.raw`
import sys, zipfile
source, output = sys.argv[1:]
with zipfile.ZipFile(source) as original, zipfile.ZipFile(output, 'w') as out:
    for item in original.infolist():
        data = original.read(item.filename)
        if item.filename == 'content.opf':
            xml = data.decode('utf8').replace('</manifest>', '<item id="notes" href="notes.xhtml" media-type="application/xhtml+xml"/><item id="next" href="next.xhtml" media-type="application/xhtml+xml"/><item id="appendix" href="appendix.xhtml" media-type="application/xhtml+xml"/></manifest>')
            xml = xml.replace('<itemref idref="ch1"/>', '<itemref idref="notes" linear="no"/><itemref idref="ch1"/><itemref idref="next"/><itemref idref="appendix" linear="no"/>')
            data = xml.encode('utf8')
        out.writestr(item, data)
    out.writestr('notes.xhtml', '<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Supplementary Notes</h1><p>Manual notes remain accessible.</p></body></html>')
    out.writestr('next.xhtml', '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Second Part. The Return!</title></head><body><h1>Next Main Chapter</h1><p>The main story continues.</p></body></html>')
    out.writestr('appendix.xhtml', '<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Appendix</h1><p>This chapter can be read directly.</p></body></html>')
`;
execFileSync('python3', ['-c', build, join(root, '../../../e2e/fixtures/sample-image.epub'), fixture]);
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 } });
  await page.addInitScript(() => {
    window.mediaActions = {};
    Object.defineProperty(navigator, 'mediaSession', { value: {
      metadata: null, playbackState: 'none',
      setActionHandler(action, handler) { window.mediaActions[action] = handler; },
    } });
  });
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      return route.fulfill({ status: 200, contentType, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  const setSleep = async value => { await page.locator('#reader-options > summary').click(); await page.locator('#sleep').selectOption(value); await page.locator('#reader-options > summary').click(); };
  await page.locator('#file').setInputFiles(fixture);
  await page.waitForFunction(() => document.querySelector('#chapter').options.length === 4 && !document.querySelector('#play').disabled);
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  assert.match(await page.locator('#chapter-eta').textContent(), /^Narration left ~/);
  assert.match(await page.locator('#narration-remaining').textContent(), /^Narration left: ~/);
  await page.locator('#chapter-track').evaluate(track => {
    track.value = track.max;
    track.dispatchEvent(new Event('input', { bubbles: true }));
  });
  assert.match(await page.locator('#chapter-preview-eta').textContent(), /^After seek · Narration left ~/);
  assert.match(await page.locator('#chapter-eta').textContent(), /^Narration left ~/);
  if (process.env.NARRATOR_RUN_OUT) {
    await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'web-narration-seek-320.png') });
  }
  assert.doesNotMatch(await page.locator('#content').textContent(), /Manual notes remain accessible/);
  await page.keyboard.press('Escape');
  await page.locator('#content').focus();
  await page.keyboard.press('ArrowUp');
  assert.equal(await page.locator('#chapter').inputValue(), '0');
  assert.equal(await page.locator('.sentence.selected').textContent(), 'Manual notes remain accessible.');
  await page.keyboard.press('ArrowDown');
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  assert.equal(await page.locator('#chapter-track').inputValue(), '1');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  console.log('PASS manual stepping includes supplementary material and stays stopped');
  await page.locator('#background-playback').evaluate(control => {
    control.checked = true;
    control.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await page.evaluate(() => window.mediaActions.previoustrack());
  assert.equal(await page.locator('#chapter').inputValue(), '0');
  assert.equal(await page.locator('.sentence.selected').textContent(), 'Manual notes remain accessible.');
  assert.equal(await page.evaluate(() => navigator.mediaSession.metadata.title), 'Supplementary Notes');
  await page.evaluate(() => window.mediaActions.nexttrack());
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  assert.equal(await page.locator('#chapter-track').inputValue(), '1');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  console.log('PASS browser media next and previous follow the same supplementary chapter order');
  await setSleep('chapter');
  await page.locator('#chapter').selectOption('0');
  await page.getByText('Manual notes remain accessible.', { exact: false }).waitFor();
  assert.equal(await page.locator('#sleep').inputValue(), 'chapter', 'an explicitly selected chapter keeps chapter sleep armed');
  assert.equal(await page.locator('#sleep-indicator').textContent(), '· Sleep');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  await page.waitForFunction(async () => {
    const db = await new Promise((resolve, reject) => { const r = indexedDB.open('narrator-rust-web'); r.onsuccess = () => resolve(r.result); r.onerror = () => reject(r.error); });
    const rows = await new Promise((resolve, reject) => { const r = db.transaction('books').objectStore('books').getAll(); r.onsuccess = () => resolve(r.result); r.onerror = () => reject(r.error); });
    return rows.length === 1 && rows[0].chapter === 0;
  });
  const id = new URLSearchParams(new URL(page.url()).hash.slice(1)).get('book');
  assert.match(id, /^[a-f0-9]{64}$/);
  await page.reload();
  await page.waitForFunction(() => !document.querySelector('#play').disabled && document.querySelector('#chapter').value === '0');
  await page.getByText('Manual notes remain accessible.', { exact: false }).waitFor();
  assert.equal(await page.locator('#sleep').inputValue(), 'off', 'a restored bookmark does not rearm chapter sleep');
  await page.evaluate(async id => {
    const db = await new Promise((resolve, reject) => {
      const request = indexedDB.open('narrator-rust-web');
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    await new Promise((resolve, reject) => {
      const tx = db.transaction('books', 'readwrite');
      tx.oncomplete = resolve;
      tx.onerror = tx.onabort = () => reject(tx.error);
      const store = tx.objectStore('books');
      const request = store.get(id);
      request.onsuccess = () => {
        const saved = request.result;
        delete saved.positionVersion;
        store.put({ ...saved, chapter: 2, sentence: 2 });
      };
    });
    db.close();
  }, id);
  for (let visit = 0; visit < 2; visit++) {
    await page.reload();
    await page.waitForFunction(() => document.querySelector('#chapter').value === '2');
    assert.equal(await page.locator('.sentence.selected').textContent(), 'The main story continues.');
    await page.waitForFunction(async () => {
      const { listBooks } = await import('/storage.js');
      const [saved] = await listBooks();
      return saved?.chapter === 2 && saved.sentence === 3 && saved.positionVersion === 1;
    });
  }
  await page.evaluate(async id => {
    const { savePosition } = await import('/storage.js');
    await savePosition(id, 2, 3, null, true, 'Second Part. The Return!');
  }, id);
  await page.reload();
  await page.waitForFunction(() => document.querySelector('#chapter-eta').textContent === 'Narration complete · later chapters available');
  assert.match(await page.locator('#chapter-position').textContent(), / · 100%$/);
  assert.equal(await page.locator('#chapter-queue').textContent(), '0 ready');
  if (process.env.NARRATOR_RUN_OUT) {
    await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'web-narration-complete-reopened-320.png') });
  }
  await page.selectOption('#chapter', '3');
  assert.match(await page.locator('#chapter-eta').textContent(), /^Book left ~/);
  assert.match(await page.locator('#narration-remaining').textContent(), /^Book left: ~/);
  console.log('Supplementary chapter restoration, estimate scope and one-time legacy title position migration: passed');
} finally {
  await browser.close();
  await rm(temp, { recursive: true, force: true });
}
