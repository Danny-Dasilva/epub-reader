// Compare the precomputed-twiddle decoder with the retained baseline in an
// actual browser. This synthetic timing is not a phone or end-to-end benchmark.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.route('https://decoder.test/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/') return route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html>' });
    const files = {
      '/before.mjs': '../../benchmarks/results/leokani-web-decoder-2026-11-09/baseline.mjs',
      '/after.mjs': 'leokani-decoder.js',
    };
    if (!Object.hasOwn(files, path)) return route.abort();
    return route.fulfill({ status: 200, contentType: 'text/javascript', body: await readFile(join(root, files[path])) });
  });
  await page.goto('https://decoder.test/');
  const result = await page.evaluate(async () => {
    const before = (await import('/before.mjs')).decodeSpectrum;
    const after = (await import('/after.mjs')).decodeSpectrum;
    const frames = 300, mag = new Float32Array(513 * frames), phase = new Float32Array(mag.length);
    let seed = 12345;
    for (let i = 0; i < mag.length; i++) {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; mag[i] = seed / 4294967296 * 0.1;
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; phase[i] = seed / 4294967296 * 6.28 - 3.14;
    }
    before(mag, phase, frames); after(mag, phase, frames);
    const timings = { before: [], after: [] };
    let reference, optimized;
    for (let trial = 0; trial < 8; trial++) {
      for (const name of trial % 2 ? ['after', 'before'] : ['before', 'after']) {
        const started = performance.now();
        const pcm = (name === 'before' ? before : after)(mag, phase, frames);
        timings[name].push(performance.now() - started);
        if (name === 'before') reference = pcm; else optimized = pcm;
      }
    }
    const a = new Uint32Array(reference.buffer), b = new Uint32Array(optimized.buffer);
    const equal = a.length === b.length && a.every((sample, i) => sample === b[i]);
    return { frames, samples: a.length, timingsMs: timings, equal };
  });
  assert.equal(result.equal, true, 'PCM must match baseline sample bits');
  console.log(JSON.stringify(result, null, 2));
} finally { await browser.close(); }
