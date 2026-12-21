import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import assert from 'node:assert/strict';

const dir = resolve(process.argv[2] ?? '/tmp/narrator-wasm-normalize-pkg');
const expected = JSON.parse(await readFile(join(dir, 'baseline.json')));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.route('https://normalize.test/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/') return route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html>' });
    if (!['/normalizer.js', '/normalizer_bg.wasm'].includes(path)) return route.abort();
    return route.fulfill({ status: 200, contentType: path.endsWith('.wasm') ? 'application/wasm' : 'text/javascript', body: await readFile(join(dir, path)) });
  });
  await page.goto('https://normalize.test/');
  const actual = await page.evaluate(async texts => {
    const m = await import('/normalizer.js');
    await m.default('/normalizer_bg.wasm');
    return texts.map(text => ({ text, normalized: m.normalize(text), mapping: JSON.parse(m.map_json(text)) }));
  }, expected.map(item => item.text));
  assert.deepEqual(actual, expected);
  console.log(`WASM normalizer and source mapping matched native for ${actual.length} cases`);
} finally { await browser.close(); }
