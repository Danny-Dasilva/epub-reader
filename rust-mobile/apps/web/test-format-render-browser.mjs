import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({headless:true, ...(process.env.BENCH_CHROMIUM_PATH ? {executablePath:process.env.BENCH_CHROMIUM_PATH} : {})});
try {
  const page = await browser.newPage();
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname.slice(1) || 'index.html';
    if (path.includes('..')) return route.abort();
    try {
      const body = await readFile(join(root,path));
      await route.fulfill({status:200,contentType:path.endsWith('.wasm')?'application/wasm':path.endsWith('.js')?'text/javascript':'text/html',body});
    } catch { await route.fulfill({status:404}); }
  });
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles(join(root,'../../benchmarks/results/android-format-plan-2026-11-09/smoke/fixture.epub'));
  await page.waitForFunction(() => !document.querySelector('#chapter').disabled, null, {timeout:30_000});
  const styled = await page.locator('.sentence').filter({hasText:'Amber lanterns sparkle'}).first().locator('span').evaluateAll(spans => spans.map(span => ({
    text:span.textContent, bold:span.style.fontWeight, italic:span.style.fontStyle, underline:span.style.textDecoration
  })));
  assert.deepEqual(styled.slice(0,4), [
    {text:'Amber ',bold:'bold',italic:'',underline:''},
    {text:'lanterns sparkle',bold:'bold',italic:'italic',underline:''},
    {text:' while ',bold:'',italic:'',underline:''},
    {text:'gentle raindrops',bold:'',italic:'',underline:'underline'},
  ]);
  console.log('Nested formatting browser integration: passed');
} finally { await browser.close(); }
