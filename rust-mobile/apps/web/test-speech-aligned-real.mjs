// Real Phonon + nested CTC worker + Web Audio scheduling integration.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const model = process.env.NARRATOR_PHONON_MODEL ?? join(root, '../../assets/android/models/phonon-31m-en');
const allowed = new Set(['config.json', 'tokenizer.json', 'model.q8.gguf', 'default-voice.safetensors']);
const server = createServer(async (request, response) => {
  const path = new URL(request.url, 'http://127.0.0.1').pathname;
  const isModel = path.startsWith('/test-model/');
  const name = isModel ? path.slice('/test-model/'.length) : path === '/' ? 'index.html' : path.slice(1);
  if (name.includes('..') || (isModel && !allowed.has(name))) { response.writeHead(404).end(); return; }
  const file = resolve(isModel ? model : root, name);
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
  await page.evaluate(async () => {
    const { SpeechPlayer } = await import('/speech.js');
    const { WordAlignmentClient } = await import('/alignment-service.js');
    const model = { weights: { q8: '/test-model/model.q8.gguf' }, tokenizer: '/test-model/tokenizer.json',
      config: '/test-model/config.json', voices: { default: '/test-model/default-voice.safetensors' }, defaultVoice: 'default' };
    window.events = []; window.words = []; window.segments = []; window.samples = 0; window.beats = 0;
    window.beatTimer = setInterval(() => window.beats++, 10);
    const copy = AudioBuffer.prototype.copyToChannel;
    AudioBuffer.prototype.copyToChannel = function (pcm, ...rest) { window.samples += pcm.length; return copy.call(this, pcm, ...rest); };
    const player = new SpeechPlayer(message => window.events.push(message), { model, threads: 1 });
    window.player = player;
    void player.play([{ chapter: 0, start: 0, text: 'The lighthouse shines brightly.' }],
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
      });
  });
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
  console.log(`Real Phonon + CTC playback: ${actual.samples} samples, ${actual.words.length} observed word callbacks`);
  const prepared = await page.evaluate(async () => {
    const { WordAlignmentClient } = await import('/alignment-service.js');
    const segment = { chapter: 0, start: 0, text: 'We read through the night.' };
    const phases = [];
    window.player.clearPrepared();
    await window.player.preload([segment], 'phonon', state => phases.push(state.phase), async () => new WordAlignmentClient());
    const hasTiming = window.player.hasPreparedAsr('phonon', segment.text);
    window.events.length = window.words.length = 0;
    window.playbackAlignerRequests = 0;
    void window.player.play([segment], () => {}, {
      createAligner: async () => { window.playbackAlignerRequests++; return new WordAlignmentClient(); },
      onWarning: message => window.events.push(message),
      onWord: (_segment, word) => { if (word) window.words.push(word); },
    });
    return { phases, hasTiming };
  });
  assert.equal(prepared.hasTiming, true);
  assert.deepEqual(prepared.phases.filter(phase => phase === 'retained' || phase === 'aligned'), ['retained', 'aligned']);
  await page.waitForFunction(() => window.events.some(message => message === 'Playback finished.' || message.startsWith('Playback failed:')), null, { timeout: 120_000 });
  const reused = await page.evaluate(() => ({ events: window.events, wordCount: window.words.length, aligners: window.playbackAlignerRequests }));
  assert.ok(reused.events.includes('Playback finished.'), reused.events.join('\n'));
  assert.ok(reused.wordCount > 0);
  assert.equal(reused.aligners, 0);
  console.log(`Real prepared Phonon + CTC: ${reused.wordCount} observed callbacks from cached timing, no playback alignment worker`);
} finally { await browser.close(); await new Promise(resolve => server.close(resolve)); }
