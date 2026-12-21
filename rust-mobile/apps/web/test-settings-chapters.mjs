import { usePhonon } from './reader-test-controls.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const root = dirname(fileURLToPath(import.meta.url));
const output = process.env.NARRATOR_RUN_OUT;
const fixture = execFileSync('python3', ['-c', `
import io, re, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as sample:
    mimetype = sample.read('mimetype')
    container = sample.read('META-INF/container.xml')
    package = sample.read('OEBPS/content.opf').decode()
out = io.BytesIO()
chapters = range(1, 106)
manifest = ''.join(f'<item id="ch{i}" href="chapter{i}.xhtml" media-type="application/xhtml+xml"/>' for i in chapters)
spine = ''.join(f'<itemref idref="ch{i}"/>' for i in chapters)
package = re.sub(r'<manifest>.*?</manifest>', f'<manifest>{manifest}</manifest>', package, flags=re.S)
package = re.sub(r'<spine>.*?</spine>', f'<spine>{spine}</spine>', package, flags=re.S)
with zipfile.ZipFile(out, 'w') as epub:
    epub.writestr('mimetype', mimetype)
    epub.writestr('META-INF/container.xml', container)
    epub.writestr('OEBPS/content.opf', package)
    for i in chapters:
        epub.writestr(f'OEBPS/chapter{i}.xhtml', f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Chapter {i}</title></head><body><p>Chapter {i} begins here. The lantern illuminates the page.</p></body></html>')
sys.stdout.buffer.write(out.getvalue())
`, join(root, '../../../e2e/fixtures/sample.epub')]);
if (output) {
  await mkdir(output, { recursive: true });
  await writeFile(join(output, '105-chapters.epub'), fixture);
}

const browser = await chromium.launch({
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}),
});
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 }, hasTouch: true });
  await usePhonon(page);
  await page.route('https://reader.example/**', async route => {
    const file = new URL(route.request().url()).pathname.slice(1) || 'index.html';
    if (file === 'vendor/phonon-tts/index.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `
        export class PhononTTS { static async load() { return { sampleRate: 24000,
          stream() { return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(240000); } }; }
        }; } }
      ` });
    }
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : /\.(m?js)$/.test(file) ? 'text/javascript' : 'text/html';
      return route.fulfill({ contentType, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles({ name: '105-chapters.epub', mimeType: 'application/epub+zip', buffer: fixture });
  const chapter = page.locator('#chapter');
  const settings = page.getByLabel('Settings', { exact: true });
  const choices = page.getByRole('region', { name: 'Chapters' });
  const rows = choices.locator('#settings-chapter-list button');
  const next = choices.getByRole('button', { name: 'Next chapter page' });
  const previous = choices.getByRole('button', { name: 'Previous chapter page' });
  await chapter.waitFor();
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await settings.tap();
  await choices.waitFor();
  assert.equal(await rows.count(), 50);
  assert.equal(await rows.first().getAttribute('aria-current'), 'true');
  assert.equal(await previous.isDisabled(), true);
  await next.tap();
  await next.tap();
  const last = choices.getByRole('button', { name: 'Chapter 105: Chapter 105', exact: true });
  await last.scrollIntoViewIfNeeded();
  assert.equal(await rows.count(), 5);
  assert.equal(await choices.getByRole('status').textContent(), '101–105 of 105');
  assert.equal(await previous.evaluate(el => el === document.activeElement), true);
  const bounds = await last.boundingBox();
  assert.ok(bounds && bounds.x >= 0 && bounds.x + bounds.width <= 320 && bounds.height >= 44, JSON.stringify(bounds));
  if (output) await page.screenshot({ path: join(output, 'settings-320.png') });
  await last.tap();
  await choices.waitFor({ state: 'hidden' });
  assert.equal(await chapter.inputValue(), '104');
  assert.equal(await settings.evaluate(el => el === document.activeElement), true);
  assert.equal(await page.locator('#play').textContent(), 'Play');

  await page.waitForFunction(async () => {
    const { readBookEntry } = await import('/storage.js');
    const id = new URLSearchParams(location.hash.slice(1)).get('book');
    return (await readBookEntry(id))?.chapter === 104;
  });
  await page.reload();
  await page.waitForFunction(() => document.querySelector('#chapter').value === '104');
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#play').textContent.trim() === 'Pause');
  await settings.focus();
  await settings.press('Enter');
  await choices.waitFor();
  assert.equal(await last.getAttribute('aria-current'), 'true');
  await previous.press('Enter');
  const chapter100 = choices.getByRole('button', { name: 'Chapter 100: Chapter 100', exact: true });
  await chapter100.press('Enter');
  await choices.waitFor({ state: 'hidden' });
  assert.equal(await chapter.inputValue(), '99');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  await page.locator('#show-library').click();
  await settings.click();
  assert.equal(await choices.isHidden(), true);
  console.log('PASS 105 chapters, 175% text at 320 px, touch and keyboard selection, quiet chapter jumps during playback, focus, saved position and library isolation');
} finally {
  await browser.close();
}
