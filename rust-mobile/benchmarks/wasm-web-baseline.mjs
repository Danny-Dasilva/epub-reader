#!/usr/bin/env node
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { performance } from 'node:perf_hooks';
import { resolve } from 'node:path';
import os from 'node:os';

const fixture = resolve(process.argv[2] || 'e2e/fixtures/sample.epub');
const count = Number(process.argv[3] || 3);
if (!Number.isSafeInteger(count) || count < 1 || count > 100) throw Error('iterations must be 1–100');
const bytes = await readFile(fixture);
const url = process.env.BENCH_URL || 'http://127.0.0.1:3419';
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}),
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--autoplay-policy=no-user-gesture-required'] });
const trials = [];
try {
  for (let index = 0; index < count; index++) {
    const context = await browser.newContext();
    const page = await context.newPage();
    try {
      const startNavigation = performance.now();
      await page.goto(url, {waitUntil: 'networkidle', timeout: 60000});
      await page.locator('#file').waitFor({state:'attached'});
      const navigationToFileInputReadyMs = performance.now() - startNavigation;
      const startImport = performance.now();
      await page.locator('#file').setInputFiles(fixture);
      await page.locator('#content #sentence-0').waitFor({state:'visible', timeout:90000});
      await page.waitForFunction(() => !!document.querySelector('#content #sentence-0')?.textContent?.trim(), null, {timeout:90000});
      const importToFirstSentenceVisibleMs = performance.now() - startImport;
      // Fresh context starts with an empty IndexedDB library. The prototype
      // refreshes this select only after saveBook resolves; this is a separate
      // completion boundary from visible text, which may arrive sooner.
      await page.waitForFunction(() => document.querySelector('#library')?.options.length > 1, null, {timeout:90000});
      const importToPersistedLibraryVisibleMs = performance.now() - startImport;
      trials.push({ navigationToFileInputReadyMs, importToFirstSentenceVisibleMs,
        importToPersistedLibraryVisibleMs,
        firstSentence: await page.locator('#content #sentence-0').innerText() });
    } finally { await context.close(); }
  }
  console.log(JSON.stringify({schema:1,kind:'rust-wasm-web-prototype',timestamp:new Date().toISOString(),
    environment:{platform:os.platform(),release:os.release(),arch:os.arch(),cpus:os.cpus().length,
      cpu:os.cpus()[0]?.model,browser:browser.version(),url,headless:true},
    fixture:{path:fixture,bytes:bytes.length,sha256:createHash('sha256').update(bytes).digest('hex')},
    limitations:['Desktop host only; not an Android result.',
      'Fresh browser context, warm OS and browser process caches.',
      'Prototype persists original EPUB and chapter; current app persists a different parsed document. Audio and overall feature parity remain absent.',
      'Import-to-visible includes file input transfer and DOM rendering; WASM initialization may overlap import.'],trials},null,2));
} finally { await browser.close(); }
