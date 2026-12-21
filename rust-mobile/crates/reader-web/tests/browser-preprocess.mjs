// Compare actual browser WASM preprocessing against retained native output.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { gunzipSync } from 'node:zlib';

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, '../../../apps/web');
const raw = await readFile(join(here, 'fixtures/native-preprocess.f32'));
const expected = Array.from({ length: raw.length / 4 }, (_, index) => raw.readFloatLE(index * 4));
const recordedRaw = gunzipSync(await readFile(resolve(here, '../../../benchmarks/results/align-thread-study/input.f32.gz')));
const recordedInput = Array.from({ length: recordedRaw.length / 4 }, (_, index) => recordedRaw.readFloatLE(index * 4));
const recordedExpectedRaw = gunzipSync(await readFile(join(here, 'fixtures/recorded-preprocess.f32.gz')));
const recordedExpected = Array.from({ length: recordedExpectedRaw.length / 4 }, (_, index) => recordedExpectedRaw.readFloatLE(index * 4));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.route('https://preprocess.test/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/') return route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html><title>CTC preprocessing</title>' });
    if (!['/pkg/reader_web.js', '/pkg/reader_web_bg.wasm'].includes(path)) return route.abort();
    return route.fulfill({ status: 200, contentType: path.endsWith('.wasm') ? 'application/wasm' : 'text/javascript', body: await readFile(join(app, path)) });
  });
  await page.goto('https://preprocess.test/');
  const result = await page.evaluate(async recordedInput => {
    const core = await import('/pkg/reader_web.js');
    await core.default('/pkg/reader_web_bg.wasm');
    const values = [];
    for (const length of [600, 601, 1537]) {
      const pcm = Float32Array.from({ length }, (_, i) => ((i * 37 % 101) - 50) / 64);
      values.push(...core.ctc_preprocess_24khz(pcm));
    }
    const rejected = [];
    for (const pcm of [new Float32Array(599), new Float32Array(600), Float32Array.from({length: 600}, (_, i) => i === 3 ? NaN : 0.1)]) {
      try { core.ctc_preprocess_24khz(pcm); rejected.push(false); }
      catch { rejected.push(true); }
    }
    const recorded = Array.from(core.ctc_preprocess_24khz(new Float32Array(recordedInput)));
    return { values, recorded, rejected };
  }, recordedInput);
  assert.equal(result.values.length, expected.length);
  let max = 0;
  for (let i = 0; i < expected.length; i++) max = Math.max(max, Math.abs(expected[i] - result.values[i]));
  assert.ok(max < 2e-6, `native/WASM preprocessing max error ${max}`);
  assert.equal(result.recorded.length, recordedExpected.length);
  let recordedMax = 0;
  for (let i = 0; i < recordedExpected.length; i++) recordedMax = Math.max(recordedMax, Math.abs(recordedExpected[i] - result.recorded[i]));
  assert.ok(recordedMax < 2e-6, `recorded native/WASM max error ${recordedMax}`);
  assert.deepEqual(result.rejected, [true, true, true]);
  console.log(`Browser WASM preprocessing native parity passed; synthetic max ${max}, recorded max ${recordedMax}`);
} finally { await browser.close(); }
