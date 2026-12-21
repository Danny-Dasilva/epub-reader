// Real Sky + CTC worker + Web Audio scheduling integration.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const server = createServer(async (request, response) => {
  const path = new URL(request.url, 'http://127.0.0.1').pathname;
  const name = path === '/' ? 'index.html' : path.slice(1);
  if (name.includes('..')) { response.writeHead(404).end(); return; }
  const file = resolve(root, name);
  try {
    const size = (await stat(file)).size;
    const type = name.endsWith('.wasm') ? 'application/wasm' : /\.(?:mjs|js)$/.test(name) ? 'text/javascript' : name.endsWith('.html') ? 'text/html' : 'application/octet-stream';
    response.writeHead(200, { 'content-type': type, 'content-length': size });
    createReadStream(file).pipe(response);
  } catch { response.writeHead(404).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, args: ['--autoplay-policy=no-user-gesture-required'], ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.evaluate(async generationSpeed => {
    const { SpeechPlayer } = await import('/speech.js');
    const { WordAlignmentClient } = await import('/alignment-service.js');
    window.events = []; window.words = []; window.segments = []; window.samples = 0; window.beats = 0;
    window.beatTimer = setInterval(() => window.beats++, 10);
    const copy = AudioBuffer.prototype.copyToChannel;
    AudioBuffer.prototype.copyToChannel = function (pcm, ...rest) { window.samples += pcm.length; return copy.call(this, pcm, ...rest); };
    const player = new SpeechPlayer(message => window.events.push(message));
    if (!player.setGenerationSpeed(generationSpeed)) throw new Error('Invalid test generation speed');
    void player.play([{ chapter: 0, start: 0, text: 'The ocean rolls gently.' }],
      (index, segment) => window.segments.push([index, segment.chapter, segment.start]), {
        createAligner: async () => {
          const client = new WordAlignmentClient();
          return { close: () => client.close(), async align(...args) {
            const start = window.beats;
            const result = await client.align(...args);
            window.beatsDuringAlignment = window.beats - start;
            return result;
          } };
        },
        onWarning: message => window.events.push(message),
        onWord: (_segment, word) => { if (word) window.words.push(word); },
      }, 'sky');
  }, Number(process.env.NARRATOR_SKY_SPEED ?? 105));
  await page.waitForFunction(() => window.events.some(message => message === 'Playback finished.' || message.startsWith('Playback failed:')), null, { timeout: 120_000 });
  const actual = await page.evaluate(() => { clearInterval(window.beatTimer); return { events: window.events, words: window.words, segments: window.segments, samples: window.samples, beats: window.beatsDuringAlignment }; });
  assert.ok(actual.events.includes('Playback finished.'), actual.events.join('\n'));
  assert.ok(!actual.events.some(message => message.startsWith('Word highlighting unavailable')), actual.events.join('\n'));
  assert.ok(actual.samples > 0);
  assert.deepEqual(actual.segments, [[0, 0, 0]]);
  assert.ok(actual.words.length > 0, 'expected at least one clock-driven word callback');
  assert.ok(actual.beats > 0, 'the main thread should remain responsive during alignment');
  for (const word of actual.words) {
    assert.ok(Number.isInteger(word.sourceStart) && Number.isInteger(word.sourceEnd));
    assert.ok(word.sourceStart < word.sourceEnd && word.startFrame < word.endFrame && word.endFrame <= actual.samples);
  }
  console.log(`Real Sky + CTC playback: ${actual.samples} samples, ${actual.words.length} observed word callbacks`);
} finally { await browser.close(); await new Promise(resolve => server.close(resolve)); }
