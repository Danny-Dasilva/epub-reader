import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { tmpdir } from 'node:os';
import { spawnSync } from 'node:child_process';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';

function fixture() {
  const frames = 24000, bytes = Buffer.alloc(44 + frames * 2);
  bytes.write('RIFF', 0); bytes.writeUInt32LE(bytes.length - 8, 4); bytes.write('WAVEfmt ', 8);
  bytes.writeUInt32LE(16, 16); bytes.writeUInt16LE(1, 20); bytes.writeUInt16LE(1, 22);
  bytes.writeUInt32LE(24000, 24); bytes.writeUInt32LE(48000, 28); bytes.writeUInt16LE(2, 32);
  bytes.writeUInt16LE(16, 34); bytes.write('data', 36); bytes.writeUInt32LE(frames * 2, 40);
  for (let i = 0; i < frames; i++) bytes.writeInt16LE(Math.round(Math.sin(i * .1) * 5000), 44 + i * 2);
  return bytes;
}
const root = dirname(fileURLToPath(import.meta.url));
const server = createServer(async (request, response) => {
  const name = request.url === '/' ? 'index.html' : request.url.slice(1);
  if (!['index.html', 'annotate.js'].includes(name)) { response.writeHead(404).end(); return; }
  try { response.writeHead(200, { 'content-type': name.endsWith('.js') ? 'text/javascript' : 'text/html' }); response.end(await readFile(join(root, name))); }
  catch { response.writeHead(500).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  const data = fixture();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.locator('#file').setInputFiles({ name: 'fixture.wav', mimeType: 'audio/wav', buffer: data });
  await page.locator('#words').fill('Hello\nworld');
  await page.locator('#start').click();
  await page.getByText('1 / 2: Hello').waitFor();
  await page.locator('#export').click();
  await page.getByRole('alert').getByText('Mark valid', { exact: false }).waitFor();
  async function mark(number, button) {
    await page.locator('#frame').fill(String(number));
    await page.locator('#frame').dispatchEvent('change');
    await page.locator(button).click();
  }
  await mark(2400, '#mark-start'); await mark(4800, '#mark-end');
  await page.locator('#next').click();
  await mark(6000, '#mark-start'); await mark(9600, '#mark-end');
  assert.equal(await page.locator('#error').textContent(), '');
  const pending = page.waitForEvent('download');
  await page.locator('#export').click();
  const download = await pending;
  const stream = await download.createReadStream(), chunks = [];
  for await (const chunk of stream) chunks.push(chunk);
  const result = JSON.parse(Buffer.concat(chunks).toString());
  assert.equal(result.audio_sha256, createHash('sha256').update(data).digest('hex'));
  assert.equal(result.sample_rate, 24000);
  assert.equal(result.frames, 24000);
  assert.deepEqual(result.words.map(row => row.reference), [[2400, 4800], [6000, 9600]]);
  assert.ok(result.words.every(row => row.predicted === null));
  const temp = await mkdtemp(join(tmpdir(), 'narrator-annotation-'));
  try {
    const wav = join(temp, 'audio.wav'), annotations = join(temp, 'annotations.json');
    await writeFile(wav, data);
    await writeFile(annotations, JSON.stringify(result));
    const evaluation = spawnSync('python3', [join(root, '../evaluate-word-timing.py'), annotations, wav], { encoding: 'utf8' });
    assert.equal(evaluation.status, 0, evaluation.stderr);
    assert.equal(JSON.parse(evaluation.stdout).coverage, 0);
    await writeFile(annotations, JSON.stringify({ ...result, frames: result.frames + 1 }));
    const badFrames = spawnSync('python3', [join(root, '../evaluate-word-timing.py'), annotations, wav], { encoding: 'utf8' });
    assert.notEqual(badFrames.status, 0);
    assert.match(badFrames.stderr, /frame count does not match PCM WAV header/);
    await writeFile(annotations, JSON.stringify(result));
    const predictionPath = join(temp, 'predictions.json');
    await writeFile(predictionPath, JSON.stringify({ audio_sha256: result.audio_sha256,
      sample_rate: result.sample_rate, words: [{ id: 'word-0001', text: 'Hello', predicted: [2400, 4800] }] }));
    const joined = spawnSync('python3', [join(root, '../merge-word-annotations.py'), annotations, predictionPath], { encoding: 'utf8' });
    assert.equal(joined.status, 0, joined.stderr);
    await writeFile(annotations, joined.stdout);
    const partial = spawnSync('python3', [join(root, '../evaluate-word-timing.py'), annotations, wav], { encoding: 'utf8' });
    assert.equal(partial.status, 0, partial.stderr);
    assert.equal(JSON.parse(partial.stdout).coverage, .5);
  } finally { await rm(temp, { recursive: true, force: true }); }
  console.log('Word annotation validation, frame marks, export and evaluator: passed');
} finally { await browser.close(); await new Promise(resolve => server.close(resolve)); }
