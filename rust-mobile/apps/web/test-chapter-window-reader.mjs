import { stopPlayback, usePhonon } from './reader-test-controls.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const root = dirname(fileURLToPath(import.meta.url));
const fixture = execFileSync('python3', ['-c', `
import io, re, sys, zipfile
output = io.BytesIO()
rows = []
for index in range(180):
    name = 'Marigold Observatory' if index == 138 else 'the western hillside'
    rows.append(f'<p>The <strong>hiker</strong> surveyed {name}. A milepost showed {index} on the old road.</p>')
with zipfile.ZipFile(sys.argv[1]) as source, zipfile.ZipFile(output, 'w') as dest:
    for entry in source.infolist():
        data = source.read(entry)
        if entry.filename == 'OEBPS/chapter1.xhtml':
            body = '<body><h1>Chapter 1</h1>' + ''.join(rows) + '</body>'
            data = re.sub(r'<body>.*?</body>', body, data.decode(), flags=re.S).encode()
        elif entry.filename == 'OEBPS/content.opf':
            data = re.sub(rb'(<itemref idref="ch[23]")', rb'\\1 linear="no"', data)
        dest.writestr(entry, data)
sys.stdout.buffer.write(output.getvalue())
`, join(root, '../../../e2e/fixtures/sample.epub')]);

const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 }, reducedMotion: 'reduce' });
  await usePhonon(page);
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.addInitScript(() => {
    window.contexts = [];
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.scheduled = 0; window.contexts.push(this); }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { const owner = this; return { connect() {}, stop() {}, start() { owner.scheduled++; } }; }
    };
  });
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/vendor/phonon-tts/index.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `export class PhononTTS {
        static async load() { return { sampleRate: 24000, stream() { return {
          cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); }
        }; } }; }
      }` });
    }
    if (path === '/alignment-service.js') {
      return route.fulfill({ contentType: 'text/javascript', body: `export class WordAlignmentClient {
        async prepare() {} async align() {
          return [{sourceStart: 0, sourceEnd: 3, startFrame: 0, endFrame: 24000}];
        } close() {}
      }` });
    }
    const file = path === '/' ? 'index.html' : path.slice(1);
    const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
    try { return route.fulfill({ contentType, body: await readFile(join(root, file)) }); }
    catch { return route.fulfill({ status: 404 }); }
  });

  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles({ name: 'long-chapter.epub', mimeType: 'application/epub+zip', buffer: fixture });
  await page.waitForFunction(() => Number(document.getElementById('chapter-track').max) >= 359);
  const options = page.locator('#reader-options > summary');
  await options.click();
  await page.locator('#auto-scroll').uncheck();
  await page.locator('#word-mode').check();
  await options.click();
  const track = page.locator('#chapter-track');
  const total = Number(await track.getAttribute('max'));
  assert.ok(total >= 360);
  const sentences = page.locator('#content .sentence');
  const mountedAtStart = await sentences.count();
  assert.ok(mountedAtStart > 0 && mountedAtStart < 100);
  assert.equal(await page.getByText('Marigold Observatory', { exact: false }).count(), 0);

  const lastInFirstSection = page.locator('.chapter-window').first().locator('.sentence').last();
  const nextId = `sentence-${Number((await lastInFirstSection.getAttribute('id')).split('-')[1]) + 1}`;
  await lastInFirstSection.focus();
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight * .55));
  await page.waitForFunction(id => !document.getElementById(id), nextId);
  assert.equal(await page.locator(':focus').getAttribute('id'), await lastInFirstSection.getAttribute('id'));
  await page.keyboard.press('Tab');
  assert.equal(await page.locator(':focus').getAttribute('id'), nextId);
  await page.locator('#play').focus();
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight * .55));
  await page.waitForFunction(() => !document.querySelector('#sentence-1') && document.querySelector('.sentence'));
  const mountedAtMiddle = await sentences.count();
  assert.ok(mountedAtMiddle > 0 && mountedAtMiddle < 100);

  const trackBox = await track.boundingBox();
  await page.mouse.click(trackBox.x + trackBox.width * (320.5 / total), trackBox.y + trackBox.height / 2);
  const selected = page.locator('#content .sentence.selected');
  await selected.waitFor();
  assert.match(await selected.getAttribute('id'), /^sentence-32[01]$/);
  await page.waitForFunction(() => window.contexts.some(context => context.scheduled > 0));
  await stopPlayback(page);
  // Move back to ensure the result isn't still mounted from the committed seek.
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.waitForFunction(() => !document.querySelector('#content .sentence.selected'));

  await page.locator('#show-search').click();
  await page.locator('#search').fill('Marigold Observatory');
  const match = page.locator('#results button').filter({ hasText: 'Marigold Observatory' });
  await match.click();
  await page.waitForFunction(() => document.querySelector('.sentence.selected')?.textContent.includes('Marigold Observatory'));
  const savedId = await selected.getAttribute('id');
  assert.equal(await selected.locator('span[style*="bold"]').textContent(), 'hiker');
  await page.waitForFunction(() => window.contexts.at(-1)?.scheduled > 0);
  await page.evaluate(() => { window.contexts.at(-1).currentTime = .1; });
  const highlighted = () => CSS.highlights.get('narrator-spoken-word')?.values().next().value?.toString() === 'The';
  await page.waitForFunction(highlighted);
  // A manual scroll removes the old DOM range. Returning to the same frozen
  // audio position must paint that word on the newly inserted sentence.
  const soughtAt = await page.evaluate(() => window.scrollY);
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.waitForFunction(id => !document.getElementById(id) && !CSS.highlights.has('narrator-spoken-word'), savedId);
  await page.evaluate(y => window.scrollTo(0, y), soughtAt);
  await page.waitForFunction(highlighted);
  await stopPlayback(page);
  await page.reload();
  await page.locator(`#${savedId}.selected`).waitFor();
  await page.waitForFunction(id => {
    const rect = document.getElementById(id).getBoundingClientRect();
    return rect.top >= 0 && rect.bottom < innerHeight;
  }, savedId);
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.deepEqual(errors, []);
  const output = process.env.NARRATOR_RUN_OUT;
  if (output) {
    await mkdir(output, { recursive: true });
    await page.screenshot({ path: join(output, 'web-long-chapter-320.png') });
  }
  console.log(`PASS 320px long chapter: ${mountedAtStart}/${total} sentences mounted at open, ${mountedAtMiddle}/${total} at midpoint`);
  console.log('PASS keyboard across an unmounted section, distant pointer seek, formatted search result, remounted word mark and saved-position reload');
  const marker = page.locator('#chapter-marker');
  const markerPosition = () => marker.evaluate(el => el.style.getPropertyValue('--chapter-marker-position'));
  await track.evaluate(el => { el.value = el.max; el.dispatchEvent(new Event('change', { bubbles: true })); });
  assert.equal(await page.locator('#chapter-position').textContent(), `Sentence ${total}/${total} · 99%`);
  assert.match(await track.getAttribute('aria-valuetext'), /99%/);
  assert.notEqual(await markerPosition(), '100%');
  await page.waitForFunction(() => window.contexts.at(-1)?.scheduled > 0);
  await page.evaluate(() => { window.contexts.at(-1).currentTime = 2; });
  await page.waitForFunction(() => document.querySelector('#status').textContent === 'Playback finished.');
  assert.equal(await page.locator('#chapter-position').textContent(), `Sentence ${total}/${total} · 100%`);
  assert.equal(await markerPosition(), '100%');
  const completedTrack = await track.boundingBox();
  const completedMarker = await marker.boundingBox();
  assert.ok(completedMarker.x + completedMarker.width <= completedTrack.x + completedTrack.width - 1);
  await page.mouse.move(completedTrack.x + completedTrack.width * (1 - 0.5 / total), completedTrack.y + completedTrack.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), `Passed · ${total}/${total}`);
  await page.mouse.down();
  assert.equal(await page.locator('#chapter-preview-state').textContent(), 'ASR Ready');
  assert.equal(await page.locator('#chapter-position').textContent(), `Sentence ${total}/${total} · 100%`);
  await page.keyboard.press('Escape');
  await page.mouse.up();
  assert.equal(await page.locator('#chapter-seek-preview').isHidden(), true);
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await markerPosition(), '100%');
  await page.waitForFunction(async () => {
    const { readBookEntry } = await import('/storage.js');
    return (await readBookEntry(location.hash.slice('#book='.length)))?.finished === true;
  });
  await page.reload();
  await page.waitForFunction(expected => document.querySelector('#chapter-position').textContent === expected,
    `Sentence ${total}/${total} · 100%`);
  assert.equal(await markerPosition(), '100%');
  assert.ok(Number((await page.locator('#book-position').textContent()).match(/Book: ([\d.]+)%/)?.[1]) < 100,
    'unread supplementary chapters still count toward book progress');
  assert.deepEqual(errors, []);
  if (output) await page.screenshot({ path: join(output, 'web-long-chapter-completed-320.png') });
  console.log('PASS last sentence stays at 99% until the chapter finishes, then restores 100% after reload');
} finally { await browser.close(); }
