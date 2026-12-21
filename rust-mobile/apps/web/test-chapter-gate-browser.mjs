import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.route('https://chapter-test.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/') return route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html>' });
    if (path === '/chapter-gate.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: await readFile(join(root, 'chapter-gate.js')) });
    return route.abort();
  });
  await page.goto('https://chapter-test.example/');
  const result = await page.evaluate(async () => {
    const { ChapterGate } = await import('./chapter-gate.js');
    async function render(disarm, volumeEnabled = false) {
      const context = new OfflineAudioContext(1, 2400, 24000);
      const gate = new ChapterGate(context, () => {}, error => { throw error; });
      const buffer = context.createBuffer(1, 2400, 24000);
      buffer.getChannelData(0).fill(0.5);
      const source = context.createBufferSource(); source.buffer = buffer;
      if (volumeEnabled) {
        const volume = context.createGain(); volume.gain.value = 0.4;
        volume.gain.setValueAtTime(0.8, 0.075);
        source.connect(volume); volume.connect(gate.output);
      } else source.connect(gate.output);
      gate.record({ chapter: 0, start: 0 }, 0);
      gate.record({ chapter: 1, start: 0 }, 0.05);
      if (!gate.arm(0)) throw new Error('failed to arm');
      if (disarm && !gate.disarm()) throw new Error('failed to disarm');
      source.start(0);
      const rendered = (await context.startRendering()).getChannelData(0);
      gate.close();
      return [rendered[1000], rendered[1199], rendered[1200], rendered[2000]];
    }
    return { cutoff: await render(false), disarmed: await render(true), volume: await render(false, true) };
  });
  assert.deepEqual(result.cutoff, [0.5, 0.5, 0, 0]);
  assert.deepEqual(result.disarmed, [0.5, 0.5, 0.5, 0.5]);
  assert.ok(Math.abs(result.volume[0] - 0.2) < 1e-6);
  assert.ok(Math.abs(result.volume[1] - 0.2) < 1e-6);
  assert.deepEqual(result.volume.slice(2), [0, 0]);
  console.log('Web Audio chapter boundary render: passed');
} finally { await browser.close(); }
