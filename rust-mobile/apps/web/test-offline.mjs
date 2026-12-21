import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import http from 'node:http';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const server = http.createServer(async (request, response) => {
  const path = new URL(request.url, 'http://127.0.0.1').pathname;
  if (path.includes('..')) { response.writeHead(400).end(); return; }
  const name = path === '/' ? 'index.html' : path.slice(1);
  try {
    const body = await readFile(join(root, name));
    const type = name.endsWith('.woff2') ? 'font/woff2' : name.endsWith('.wasm') ? 'application/wasm'
      : name.endsWith('.js') ? 'text/javascript' : 'text/html';
    response.writeHead(200, { 'content-type': type });
    response.end(body);
  } catch { response.writeHead(404).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.locator('#reader-options > summary').click();
  const wordMode = page.locator('#word-mode');
  assert.equal(await wordMode.isChecked(), false);
  await wordMode.check();
  const topPosition = page.getByRole('radio', { name: 'Top', exact: true });
  await topPosition.check();
  const offlineSpeed = page.getByRole('group', { name: 'Playback speed', exact: true }).getByRole('button', { name: '1.25×', exact: true });
  await offlineSpeed.click();
  await page.locator('#reader-options > summary').click();
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.locator('#show-library').click();
  await page.locator('.book-card').waitFor();
  await context.setOffline(true);
  await page.reload();
  assert.equal(await wordMode.isChecked(), true);
  await page.locator('#reader-options > summary').click();
  assert.equal(await topPosition.isChecked(), true);
  assert.equal(await offlineSpeed.getAttribute('aria-pressed'), 'true');
  await page.locator('#reader-options > summary').click();
  await page.locator('.book-open').click();
  await page.waitForFunction(() => !document.querySelector('#chapter').disabled);
  const bookUrl = page.url();
  assert.equal(await page.locator('#playback-rate').textContent(), '1.25×');
  assert.match(bookUrl, /#book=[a-f0-9]{64}$/);
  await page.reload();
  await page.locator('#reader-view').waitFor();
  assert.equal(page.url(), bookUrl);
  assert.ok(await page.locator('#content p').count() > 0);
  assert.equal(await page.evaluate(async () => {
    const faces = await document.fonts.load('20px "Crimson Pro"', 'This');
    return faces.some(face => face.status === 'loaded');
  }), true, 'the reader font loads offline');
  await page.getByRole('button', { name: 'Search in book' }).click();
  await page.locator('#search').fill('quick');
  await page.waitForFunction(() => document.querySelector('#results mark'));
  assert.equal((await page.locator('#results mark').first().textContent()).toLowerCase(), 'quick');
  assert.match(await page.locator('#search-status').textContent(), /\d+ match(?:es)?/);
  const tab = await context.newPage();
  await tab.goto(bookUrl);
  await tab.locator('#reader-view').waitFor();
  assert.equal(await tab.locator('#play').textContent(), 'Play');
  await tab.locator('#reader-options > summary').click();
  assert.equal(await tab.locator('#word-note').isVisible(), true);
  assert.equal(await tab.getByRole('radio', { name: 'Top', exact: true }).isChecked(), true);
  await tab.locator('#word-mode').uncheck();
  await tab.reload();
  await tab.locator('#reader-view').waitFor();
  await tab.locator('#reader-options > summary').click();
  assert.equal(await tab.locator('#word-mode').isChecked(), false);
  assert.equal(await tab.locator('#word-note').isHidden(), true);
  const linked = await context.newPage();
  await linked.goto(`${bookUrl}&chapter=2&sentence=2`);
  await linked.locator('#reader-view').waitFor();
  assert.equal(await linked.locator('#chapter').inputValue(), '2');
  assert.equal(await linked.locator('#chapter-track').inputValue(), '3');
  assert.equal(await linked.locator('#play').textContent(), 'Play');
  console.log('Offline shell, stored EPUB reload, direct book and sentence URLs, word highlights, follow and playback speed: passed');
} finally {
  await browser.close();
  await new Promise(resolve => server.close(resolve));
}
