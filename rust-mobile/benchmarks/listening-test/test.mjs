import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const server = createServer(async (request, response) => {
  const name = request.url === '/' ? 'index.html' : request.url.slice(1);
  if (!['index.html', 'listening.js'].includes(name)) { response.writeHead(404).end(); return; }
  try { response.writeHead(200, { 'content-type': name.endsWith('.js') ? 'text/javascript' : 'text/html' }); response.end(await readFile(join(root, name))); }
  catch { response.writeHead(500).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const fixture = (name, sample) => {
    const frames = 24000, buffer = Buffer.alloc(44 + frames * 2);
    buffer.write('RIFF', 0); buffer.writeUInt32LE(buffer.length - 8, 4); buffer.write('WAVEfmt ', 8);
    buffer.writeUInt32LE(16, 16); buffer.writeUInt16LE(1, 20); buffer.writeUInt16LE(1, 22);
    buffer.writeUInt32LE(24000, 24); buffer.writeUInt32LE(48000, 28);
    buffer.writeUInt16LE(2, 32); buffer.writeUInt16LE(16, 34);
    buffer.write('data', 36); buffer.writeUInt32LE(frames * 2, 40);
    for (let i = 0; i < frames; i++) buffer.writeInt16LE(i % 40 < 20 ? sample : -sample, 44 + i * 2);
    return { name, mimeType: 'audio/wav', buffer };
  };
  await page.locator('#first').setInputFiles(fixture('first.wav', 1000));
  await page.locator('#second').setInputFiles(fixture('second.wav', 1000));
  await page.locator('#start').click();
  await page.getByRole('alert').getByText('The two files are identical.', { exact: false }).waitFor();
  await page.locator('#second').setInputFiles(fixture('second.wav', 1200));
  await page.locator('#trials').fill('2');
  await page.locator('#start').click();
  await page.getByText('Trial 1 of 2').waitFor();
  await page.locator('#next').click();
  await page.getByRole('alert').getByText('Choose an answer before continuing.').waitFor();
  await page.evaluate(async () => {
    const a = document.getElementById('a'), b = document.getElementById('b');
    a.muted = b.muted = true;
    await a.play();
    await b.play();
  });
  await page.waitForFunction(() => document.getElementById('a').paused && !document.getElementById('b').paused);
  await page.evaluate(() => { document.getElementById('b').currentTime = 0.95; });
  await page.waitForFunction(() => document.getElementById('b').ended);
  await page.getByLabel('About the same').check();
  await page.locator('#next').click();
  await page.getByText('Trial 2 of 2').waitFor();
  await page.getByLabel('A', { exact: true }).check();
  await page.locator('#next').click();
  const pending = page.waitForEvent('download');
  await page.locator('#download').click();
  const downloaded = await pending;
  const stream = await downloaded.createReadStream();
  const chunks = [];
  for await (const chunk of stream) chunks.push(chunk);
  const data = JSON.parse(Buffer.concat(chunks).toString());
  assert.equal(data.assignment_method, 'counterbalanced-shuffled-v1');
  assert.equal(data.trials.length, 2);
  assert.equal(data.trials[0].choice, 'equal');
  assert.equal(data.trials[0].playback.a.play_events, 1);
  assert.equal(data.trials[0].playback.b.play_events, 1);
  assert.equal(data.trials[0].playback.b.ended, true);
  assert.deepEqual(data.trials[1].playback, { a: { play_events: 0, ended: false }, b: { play_events: 0, ended: false } });
  assert.equal(data.trials[1].selected_file, data.trials[1].a);
  assert.notEqual(data.trials[0].a, data.trials[1].a, 'two-trial session balances side A');
  assert.notEqual(data.files[0].sha256, data.files[1].sha256);
  await page.locator('#restart').click();
  await page.locator('#trials').fill('5');
  await page.locator('#start').click();
  for (let trial = 0; trial < 5; trial++) {
    await page.getByLabel('About the same').check();
    await page.locator('#next').click();
  }
  const oddPending = page.waitForEvent('download');
  await page.locator('#download').click();
  const oddStream = await (await oddPending).createReadStream();
  const oddChunks = [];
  for await (const chunk of oddStream) oddChunks.push(chunk);
  const odd = JSON.parse(Buffer.concat(oddChunks).toString());
  const firstOnA = odd.trials.filter(trial => trial.a === 0).length;
  assert.ok(firstOnA === 2 || firstOnA === 3, 'odd-trial session differs by only one appearance');
  console.log('Listening comparison randomization, validation and result export: passed');
} finally { await browser.close(); await new Promise(resolve => server.close(resolve)); }
