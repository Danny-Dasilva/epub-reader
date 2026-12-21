import { chromium } from '@playwright/test';
import { mkdir, readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 } });
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname.slice(1) || 'index.html';
    if (path.includes('..')) return route.abort();
    try {
      const body = await readFile(join(root, path));
      const contentType = path.endsWith('.woff2') ? 'font/woff2' : path.endsWith('.wasm') ? 'application/wasm'
        : path.endsWith('.js') ? 'text/javascript' : 'text/html';
      await route.fulfill({ status: 200, contentType, body });
    } catch { await route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles(join(root, '../../benchmarks/results/web-block-hierarchy/fixture.epub'));
  await page.waitForFunction(() => !document.querySelector('#chapter').disabled, null, { timeout: 30_000 });
  const section = page.locator('main h2.block-heading').filter({ hasText: 'Section heading' });
  const nested = page.locator('main h3.block-heading').filter({ hasText: 'Nested heading' });
  assert.equal(await section.count(), 1);
  assert.equal(await nested.count(), 1);
  const sectionSize = await section.evaluate(node => parseFloat(getComputedStyle(node).fontSize));
  const nestedSize = await nested.evaluate(node => parseFloat(getComputedStyle(node).fontSize));
  assert.ok(sectionSize > nestedSize, `${sectionSize} should exceed ${nestedSize}`);
  const quote = page.locator('main blockquote').filter({ hasText: 'A quiet quotation.' });
  assert.equal(await quote.count(), 1);
  assert.equal(await quote.evaluate(node => getComputedStyle(node).fontStyle), 'italic');
  const item = page.locator('main .block-list-item').filter({ hasText: 'A list item.' });
  assert.equal(await item.count(), 1);
  assert.equal(await item.locator('.sentence').count(), 1);
  const body = page.locator('main p.block-paragraph').filter({ hasText: 'Ordinary body text' });
  const typography = await body.evaluate(async node => {
    const faces = await document.fonts.load('20px "Crimson Pro"', node.textContent);
    const style = getComputedStyle(node);
    return {
      loaded: faces.some(face => face.status === 'loaded'),
      size: style.fontSize,
      height: style.lineHeight,
      spacing: style.letterSpacing,
      indent: style.textIndent,
      margin: style.marginBottom,
      firstLineOffset: node.querySelector('.sentence').getClientRects()[0].left - node.getBoundingClientRect().left,
    };
  });
  assert.deepEqual(typography, {
    loaded: true, size: '20px', height: '38px', spacing: '0.2px', indent: '0px', margin: '30px', firstLineOffset: 0,
  });
  const output = process.env.NARRATOR_RUN_OUT ?? join(root, '../../benchmarks/results/web-block-hierarchy');
  await mkdir(output, { recursive: true });
  await page.screenshot({ path: join(output, 'reader.png') });
  console.log('PASS EPUB headings, list and quotation layout, Crimson Pro and original paragraph metrics');
} finally { await browser.close(); }
