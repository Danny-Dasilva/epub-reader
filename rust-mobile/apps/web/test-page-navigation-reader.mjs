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
output = io.BytesIO()
with zipfile.ZipFile(sys.argv[1]) as source, zipfile.ZipFile(output, 'w') as dest:
    for entry in source.infolist():
        data = source.read(entry)
        if entry.filename == 'OEBPS/chapter1.xhtml':
            prose = 'This sentence has nine words for reliable page counts. ' * 35
            body = '<body><h1>Chapter 1</h1><p>' + prose + '</p></body>'
            data = re.sub(r'<body>.*?</body>', body, data.decode(), flags=re.S).encode()
        dest.writestr(entry, data)
sys.stdout.buffer.write(output.getvalue())
`, join(root, '../../../e2e/fixtures/sample.epub')]);

const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 1024, height: 768 } });
  await usePhonon(page);
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/vendor/phonon-tts/index.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `export class PhononTTS {
        static async load() { return { sampleRate: 24000, stream() { return {
          cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(240000); }
        }; } }; }
      }` });
    }
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      return route.fulfill({ contentType, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.evaluate(() => {
    window.pageTurns = [];
    const marker = document.querySelector('#page-indicator');
    const animate = marker.animate.bind(marker);
    marker.animate = (keyframes, options) => {
      window.pageTurns.push(marker.getAttribute('aria-label'));
      window.pageTurnAnimation = animate(keyframes, options);
      return window.pageTurnAnimation;
    };
  });
  const marker = page.locator('#page-indicator');
  assert.equal(await marker.isVisible(), false);
  await page.locator('#file').setInputFiles({ name: 'pagination.epub', mimeType: 'application/epub+zip', buffer: fixture });
  await page.waitForFunction(() => !document.querySelector('#chapter').disabled);
  const firstLabel = await marker.getAttribute('aria-label');
  assert.equal(firstLabel, 'Page 1 of 2');
  assert.deepEqual(await page.evaluate(() => window.pageTurns), []);
  assert.ok(await marker.isVisible());
  const markerBox = await marker.boundingBox();
  const contentBox = await page.locator('#content').boundingBox();
  assert.ok(markerBox.x + markerBox.width <= contentBox.x, 'page indicator must stay in the margin');

  const track = page.locator('#chapter-track');
  await track.evaluate(input => {
    input.value = input.max;
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  assert.equal(await marker.getAttribute('aria-label'), firstLabel);
  assert.deepEqual(await page.evaluate(() => window.pageTurns), []);
  await track.evaluate(input => input.dispatchEvent(new Event('change', { bubbles: true })));
  const secondLabel = firstLabel.replace('Page 1', 'Page 2');
  assert.equal(await marker.getAttribute('aria-label'), secondLabel);
  assert.deepEqual(await page.evaluate(() => window.pageTurns), [secondLabel]);
  const colors = await marker.evaluate(indicator => {
    const cue = window.pageTurnAnimation;
    cue.pause();
    cue.currentTime = 0;
    const turned = getComputedStyle(indicator).color;
    cue.finish();
    return { turned, settled: getComputedStyle(indicator).color };
  });
  assert.deepEqual(colors, { turned: 'rgb(229, 229, 229)', settled: 'rgb(163, 163, 163)' });
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  if (output) {
    await mkdir(output, { recursive: true });
    await writeFile(join(output, 'pagination.epub'), fixture);
    await page.screenshot({ path: join(output, 'page-wide.png') });
  }

  await page.setViewportSize({ width: 320, height: 640 });
  assert.equal(await marker.isVisible(), false);
  await page.locator('.chapter-details > summary').click();
  assert.match(await page.locator('#page-position').innerText(), /^Page: 2\//);
  await page.locator('.chapter-details > summary').click();
  const next = page.getByRole('button', { name: 'Continue to next chapter' });
  await next.scrollIntoViewIfNeeded();
  if (output) await page.screenshot({ path: join(output, 'continue-mobile.png') });
  await page.setViewportSize({ width: 320, height: 1200 });
  await page.locator('.chapter-details > summary').click();
  await page.waitForFunction(() => parseFloat(getComputedStyle(document.querySelector('#content')).paddingBottom) >
    document.querySelector('#player-footer').getBoundingClientRect().height);
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const footerTop = (await page.locator('#player-footer').boundingBox()).y;
  const nextBox = await next.boundingBox();
  assert.ok(nextBox.y + nextBox.height <= footerTop, 'expanded player covers chapter continuation');
  if (output) await page.screenshot({ path: join(output, 'continue-expanded.png') });
  await page.setViewportSize({ width: 320, height: 640 });
  await page.locator('.chapter-details > summary').click();
  const oldButton = await next.elementHandle();
  await next.click();
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.locator(':focus').textContent(), `Chapter 2 of ${await page.locator('#chapter option').count()}`);
  await oldButton.evaluate(button => button.click());
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  await page.setViewportSize({ width: 1024, height: 768 });
  assert.equal(await marker.getAttribute('aria-label'), secondLabel);
  assert.deepEqual(await page.evaluate(() => window.pageTurns), [secondLabel]);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.locator('#chapter').selectOption('0');
  assert.equal(await marker.getAttribute('aria-label'), firstLabel);
  assert.deepEqual(await page.evaluate(() => window.pageTurns), [secondLabel]);

  await page.locator('#chapter').selectOption({ index: (await page.locator('#chapter option').count()) - 1 });
  assert.equal(await next.count(), 0);
  assert.equal(await page.locator('.chapter-end').getByText('You’ve reached the end of the book').count(), 1);
  await page.locator('#show-library').click();
  page.once('dialog', dialog => dialog.accept());
  await page.locator('.book-remove').click();
  await page.locator('.book-card').waitFor({ state: 'detached' });
  await marker.waitFor({ state: 'hidden' });
  await page.locator('#file').setInputFiles({ name: 'pagination.epub', mimeType: 'application/epub+zip', buffer: fixture });
  await marker.waitFor({ state: 'visible' });
  assert.equal(await marker.getAttribute('aria-label'), firstLabel);
  console.log('PASS page change brightens the wide marker, then settles without animating a preview, resize or reduced-motion change');
  console.log(`PASS page indicator ${firstLabel} → ${secondLabel}, hidden at 320 px, available in Details`);
  console.log('PASS chapter-end continuation stopped playback, focused the new chapter and ignored the detached action');
} finally { await browser.close(); }
