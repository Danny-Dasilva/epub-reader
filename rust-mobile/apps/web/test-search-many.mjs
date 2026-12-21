// Real Rust/WASM search against a temporary EPUB with more than 50 matches.
import { chromium } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const epub = execFileSync('python3', ['-c', `
import io, re, sys, zipfile
source=zipfile.ZipFile(sys.argv[1]); output=io.BytesIO()
with zipfile.ZipFile(output,'w') as dest:
 for entry in source.infolist():
  data=source.read(entry.filename)
  if entry.filename=='OEBPS/chapter1.xhtml':
   text=data.decode(); text=re.sub(r'<body>.*?</body>', '<body><h1>Chapter 1</h1><p>' + 'Needle. '*80 + '</p></body>', text, flags=re.S); data=text.encode()
  dest.writestr(entry, data)
sys.stdout.buffer.write(output.getvalue())
`, join(root, '../../../e2e/fixtures/sample.epub')]);
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 375, height: 667 } });
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try {
      const type = file.endsWith('.wasm') ? 'application/wasm' : /\.(m?js)$/.test(file) ? 'text/javascript' : 'text/html';
      return route.fulfill({ status: 200, contentType: type, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles({ name: 'many.epub', mimeType: 'application/epub+zip', buffer: epub });
  await page.waitForFunction(() => !document.querySelector('#search').disabled);
  const openSearch = page.getByRole('button', { name: 'Search in book' });
  const search = page.getByRole('searchbox', { name: 'Search in book' });
  const panel = page.getByRole('region', { name: 'Search in book' });
  assert.equal(await panel.isHidden(), true);
  await openSearch.click();
  await page.locator('#search').fill('needle');
  await page.waitForFunction(() => document.querySelector('#search-status').textContent === 'Showing 1–50 of 80 matches');
  assert.equal(await page.locator('#results button').count(), 50);
  assert.equal(await page.locator('#results mark').count(), 50);
  assert.equal(await page.locator('#results mark').first().textContent(), 'Needle');
  assert.match(await page.locator('#results .search-result-location').first().textContent(), /Chapter 1, Page 1/);
  const bounds = await page.evaluate(() => ({
    results: document.querySelector('#book-search').getBoundingClientRect().bottom,
    player: document.querySelector('#player-footer').getBoundingClientRect().top,
  }));
  assert.ok(bounds.results <= bounds.player, `search list overlaps playback controls: ${JSON.stringify(bounds)}`);
  const output = process.env.NARRATOR_RUN_OUT ?? join(root, '../../benchmarks/results/web-search-parity');
  await page.screenshot({ path: join(output, 'search-375.png') });
  await page.setViewportSize({ width: 320, height: 568 });
  await page.waitForFunction(() => document.querySelector('#book-search').getBoundingClientRect().bottom
    <= document.querySelector('#player-footer').getBoundingClientRect().top);
  await page.getByRole('button', { name: 'Clear search' }).click();
  assert.equal(await search.inputValue(), '');
  assert.equal(await search.evaluate(el => el === document.activeElement), true);
  assert.equal(await page.locator('#results button').count(), 0);
  await page.keyboard.press('Escape');
  assert.equal(await panel.isHidden(), true);
  assert.equal(await openSearch.getAttribute('aria-expanded'), 'false');
  assert.equal(await openSearch.evaluate(el => el === document.activeElement), true);
  await page.setViewportSize({ width: 320, height: 640 });
  await page.evaluate(() => {
    document.documentElement.style.fontSize = '175%';
    window.scrollTo(0, 650);
  });
  const readingScroll = await page.evaluate(() => window.scrollY);
  assert.ok(readingScroll > 100);
  if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(output, 'reader-header-320.png') });
  await page.keyboard.press('Enter');
  assert.equal(await search.evaluate(el => el === document.activeElement), true);
  assert.equal(await page.evaluate(() => window.scrollY), readingScroll);
  await search.fill('needle');
  await page.waitForFunction(() => document.querySelector('#search-status').textContent === 'Showing 1–50 of 80 matches');
  const layout = await page.evaluate(() => {
    const panel = document.querySelector('#book-search').getBoundingClientRect();
    const footer = document.querySelector('#player-footer').getBoundingClientRect();
    const results = document.querySelector('.search-body');
    const controls = [...document.querySelectorAll('.header-row > button:not([hidden]), #chapter, .header-settings summary, .search-controls button:not([hidden])')]
      .map(element => element.getBoundingClientRect());
    return { panelBottom: panel.bottom, footerTop: footer.top, firstMatchBottom: document.querySelector('#results mark').getBoundingClientRect().bottom,
      scrollable: results.scrollHeight > results.clientHeight,
      targets: controls.map(r => [r.left, r.right, r.width, r.height]) };
  });
  assert.ok(layout.scrollable && layout.firstMatchBottom <= layout.panelBottom && layout.panelBottom <= layout.footerTop &&
    layout.targets.every(([left, right, width, height]) => left >= 0 && right <= 320 && width >= 44 && height >= 44),
  JSON.stringify(layout));
  await page.locator('.search-body').evaluate(el => { el.scrollTop = el.scrollHeight; });
  assert.equal(await page.evaluate(() => window.scrollY), readingScroll);
  await page.locator('.search-body').evaluate(el => { el.scrollTop = 0; });
  if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(output, 'search-scrolled-320.png') });
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  await page.setViewportSize({ width: 375, height: 667 });
  assert.equal(await page.locator('#search-previous').isDisabled(), true);
  await page.locator('#search-next').click();
  await page.waitForFunction(() => document.querySelector('#search-status').textContent === 'Showing 51–80 of 80 matches');
  assert.equal(await page.locator('#results button').count(), 30);
  assert.equal(await page.locator('#search-next').isDisabled(), true);
  await page.locator('#search-previous').click();
  await page.waitForFunction(() => document.querySelector('#search-status').textContent === 'Showing 1–50 of 80 matches');
  await page.locator('#search-next').click();
  await page.waitForFunction(() => document.querySelector('#search-status').textContent === 'Showing 51–80 of 80 matches');
  await page.locator('#results button').first().click();
  await page.waitForFunction(() => Number(document.querySelector('.sentence.selected')?.id.split('-')[1]) >= 50);
  assert.equal(await panel.isHidden(), true);
  assert.equal(await page.locator('#search').inputValue(), '');
  assert.equal(await page.locator('#search-status').textContent(), '');
  assert.equal(await page.locator('#search-pages').evaluate(el => el.hidden), true);
  assert.equal(await page.locator('#results button').count(), 0);
  console.log('Rust/WASM sticky search, clear and dismissal, 175% text, pagination and result navigation: passed');
} finally { await browser.close(); }
