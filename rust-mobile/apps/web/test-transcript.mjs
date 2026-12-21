// Compare the compiled browser source mapper against native Phonon fixtures.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const expected = JSON.parse(await readFile(join(root, '../../crates/reader-web/tests/fixtures/phonon-transcript-reference.json')));
// Exercise a retained symbol against the generated WASM, not just the native tests.
expected.push({ text: 'A € B.', mapping: { error: "normalizer returned unsupported character '€'" } });
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.route('https://transcript.test/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/') return route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html>' });
    if (!['/pkg/reader_web.js', '/pkg/reader_web_bg.wasm'].includes(path)) return route.abort();
    return route.fulfill({ status: 200, contentType: path.endsWith('.wasm') ? 'application/wasm' : 'text/javascript', body: await readFile(join(root, path)) });
  });
  await page.goto('https://transcript.test/');
  const actual = await page.evaluate(async texts => {
    const module = await import('/pkg/reader_web.js');
    await module.default('/pkg/reader_web_bg.wasm');
    return texts.map(text => {
      try { return { words: JSON.parse(module.phonon_transcript_json(text)) }; }
      catch (error) { return { error: String(error) }; }
    });
  }, expected.map(item => item.text));
  assert.deepEqual(actual, expected.map(item => item.mapping));
  console.log(`Browser Phonon transcript mapping: ${actual.length} native parity cases passed`);
} finally { await browser.close(); }
