// Chromium integration: migrate an existing voice cache, then read it offline.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import http from 'node:http';
import assert from 'node:assert/strict';

const worker = await readFile(new URL('./sw.js', import.meta.url));
const server = http.createServer((req, res) => {
  if (req.url === '/sw.js') return res.writeHead(200, { 'content-type': 'text/javascript' }).end(worker);
  res.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html><title>cache test</title>');
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.evaluate(async () => {
    const old = await caches.open('narrator-rust-web-shell-v48');
    await old.put('/vendor/leokani/model.onnx', new Response('saved voice'));
    await navigator.serviceWorker.register('/sw.js');
    await navigator.serviceWorker.ready;
  });
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null);
  assert.equal(await page.evaluate(async () => (await caches.keys()).includes('narrator-rust-web-shell-v48')), false);
  await context.setOffline(true);
  assert.equal(await page.evaluate(async () => (await fetch('/vendor/leokani/model.onnx')).text()), 'saved voice');
  await context.close();
  console.log('Offline voice survives shell migration in Chromium');
} finally {
  await browser.close();
  await new Promise(resolve => server.close(resolve));
}
