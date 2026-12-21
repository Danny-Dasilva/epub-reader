// Real local Phonon/WASM synthesis and audio scheduling smoke test.
// Requires the pinned checkpoint staged by scripts/download-phonon.sh.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import http from 'node:http';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const model = process.env.NARRATOR_PHONON_MODEL ?? join(root, '../../assets/android/models/phonon-31m-en');
const allowed = new Set(['config.json', 'tokenizer.json', 'model.q8.gguf', 'default-voice.safetensors']);
const server = http.createServer(async (request, response) => {
  const path = new URL(request.url, 'http://127.0.0.1').pathname;
  if (path.includes('..')) { response.writeHead(400).end(); return; }
  const isModel = path.startsWith('/test-model/');
  const name = isModel ? path.slice('/test-model/'.length) : path === '/' ? 'index.html' : path.slice(1);
  if (isModel && !allowed.has(name)) { response.writeHead(404).end(); return; }
  try {
    const body = await readFile(join(isModel ? model : root, name));
    const type = name.endsWith('.wasm') ? 'application/wasm' : name.endsWith('.js') ? 'text/javascript' : name.endsWith('.html') ? 'text/html' : 'application/octet-stream';
    response.writeHead(200, { 'content-type': type });
    response.end(body);
  } catch { response.writeHead(404).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ headless: true, args: ['--autoplay-policy=no-user-gesture-required'], ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null);
  // Observe actual worker PCM messages without replacing inference or playback.
  await page.evaluate(() => {
    const NativeWorker = Worker;
    window.pcmMessages = 0;
    window.Worker = class extends NativeWorker {
      constructor(...args) {
        super(...args);
        this.addEventListener('message', ({ data }) => { if (data.type === 'chunk') window.pcmMessages++; });
      }
    };
  });
  const synthesize = async () => {
    const { SpeechPlayer } = await import('/speech.js');
    window.testEvents = [];
    window.sampleCount = 0;
    window.nonzero = false;
    window.segments = [];
    window.scheduledChunks = [];
    window.sentenceStarts = [];
    const original = AudioBuffer.prototype.copyToChannel;
    AudioBuffer.prototype.copyToChannel = function (pcm, ...args) {
      window.sampleCount += pcm.length;
      window.nonzero ||= pcm.some(value => Number.isFinite(value) && Math.abs(value) > 1e-6);
      return original.call(this, pcm, ...args);
    };
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (when, ...args) {
      window.scheduledChunks.push({ at: when, now: this.context.currentTime, duration: this.buffer.duration });
      return start.call(this, when, ...args);
    };
    const model = { weights: { q8: '/test-model/model.q8.gguf' }, tokenizer: '/test-model/tokenizer.json',
      config: '/test-model/config.json', voices: { default: '/test-model/default-voice.safetensors' }, defaultVoice: 'default' };
    const player = new SpeechPlayer(message => window.testEvents.push(message), { model, threads: 1 });
    window.testPlayer = player;
    function* chapters() {
      yield { chapter: 3, start: 2, text: 'Hello from the reader.' };
      yield { chapter: 3, start: 3, text: 'Another sentence follows.' };
      yield { chapter: 4, start: 0, text: 'A second chapter.' };
    }
    void player.play(chapters(), (index, segment) => window.segments.push([index, segment.chapter, segment.start]), null, 'phonon', {
      onQueued: segment => window.sentenceStarts.push({ chapter: segment.chapter, sentence: segment.start, index: window.scheduledChunks.length - 1 }),
    });
  };
  async function verifyPlayback() {
    await page.evaluate(synthesize);
    await page.waitForFunction(() => window.testEvents.some(message => message === 'Playback finished.' || message.startsWith('Playback failed:')), null, { timeout: 120_000 });
    const observed = await page.evaluate(() => ({ events: window.testEvents, samples: window.sampleCount, nonzero: window.nonzero,
      segments: window.segments, chunks: window.scheduledChunks, starts: window.sentenceStarts }));
    assert.ok(observed.events.includes('Playback finished.'), observed.events.join('\n'));
    assert.ok(observed.samples > 0 && observed.nonzero, 'expected non-silent PCM');
    assert.deepEqual(observed.segments, [[0, 3, 2], [1, 3, 3], [2, 4, 0]]);
    assert.equal(observed.starts.length, 3);
    const boundaries = observed.starts.slice(1).map(start => {
      const previous = observed.chunks[start.index - 1], next = observed.chunks[start.index];
      const end = previous.at + previous.duration;
      return { chapter: start.chapter, sentence: start.sentence,
        scheduledGapMs: Math.round((next.at - end) * 1000),
        remainingWhenScheduledMs: Math.round((end - next.now) * 1000) };
    });
    console.log('Sentence boundary scheduling:', JSON.stringify(boundaries));
    return observed.samples;
  }
  const count = await verifyPlayback();
  await page.evaluate(() => {
    const player = window.testPlayer;
    window.liveRateSegments = [];
    window.liveRateDone = false;
    window.liveRateQueued = 0;
    window.liveRateContext = null;
    void player.play([
      { chapter: 0, start: 0, text: 'The reader speaks this sentence at a different speed.' },
      { chapter: 0, start: 1, text: 'The next sentence continues without a restart.' },
    ], (_index, segment) => window.liveRateSegments.push(segment.start), null, 'phonon', {
      onQueued() { window.liveRateQueued++; },
    }).then(() => { window.liveRateDone = true; });
    window.liveRateContext = player.context;
  });
  await page.waitForFunction(() => window.liveRateQueued >= 2, null, { timeout: 120_000 });
  const liveRate = await page.evaluate(() => ({ accepted: window.testPlayer.setRate(1.5),
    sameContext: window.liveRateContext === window.testPlayer.context }));
  assert.deepEqual(liveRate, { accepted: true, sameContext: true });
  await page.waitForFunction(() => window.liveRateDone, null, { timeout: 120_000 });
  assert.deepEqual(await page.evaluate(() => window.liveRateSegments), [0, 1]);
  assert.equal(await page.evaluate(() => window.testEvents.at(-1)), 'Playback finished.');
  await page.evaluate(() => window.testPlayer.setRate(1));
  const preloaded = await page.evaluate(async () => {
    const player = window.testPlayer;
    player.clearPrepared();
    const segment = { chapter: 0, start: 0, text: 'A prepared sentence.' };
    const states = [];
    await player.preload([segment], 'phonon', state => states.push(state.phase));
    const messages = window.pcmMessages;
    await player.play([segment]);
    return { states, retained: player.hasPrepared('phonon', segment.text), before: messages, after: window.pcmMessages };
  });
  assert.ok(preloaded.retained);
  assert.ok(preloaded.states.includes('retained'));
  assert.equal(preloaded.after, preloaded.before, 'prepared playback must not request new PCM');
  await page.evaluate(() => {
    const player = window.testPlayer;
    player.clearPrepared();
    window.pausedPrepared = 0;
    const segments = Array.from({ length: 12 }, (_, start) => ({ chapter: 0, start, text: `The reader speaks sentence number ${start + 1}.` }));
    void player.play(segments, () => {}, null, 'phonon', { onPrepared() { window.pausedPrepared++; } });
  });
  await page.waitForFunction(() => window.pausedPrepared >= 3, null, { timeout: 120_000 });
  const pausedPreparationAt = await page.evaluate(async () => { await window.testPlayer.pause(); return window.testPlayer.context.currentTime; });
  await page.waitForFunction(() => window.pausedPrepared >= 8, null, { timeout: 120_000 });
  assert.equal(await page.evaluate(() => window.testPlayer.context.currentTime), pausedPreparationAt);
  await page.evaluate(async () => {
    const stream = window.testPlayer.stream;
    window.testPlayer.stop();
    await stream?.done?.catch(() => {});
  });
  // A stalled consumer must not accumulate an entire chapter, and cancelling
  // while the worker is credit-limited must let the next request run.
  await page.evaluate(async () => {
    window.flowModel = await window.testPlayer.modelPromise;
    window.pcmMessages = 0;
    window.flowStream = window.flowModel.stream('This long sentence is here to test speech streaming. '.repeat(25), { backpressure: true });
  });
  await page.waitForFunction(() => window.pcmMessages >= 64, null, { timeout: 120_000 });
  await page.waitForTimeout(500);
  assert.equal(await page.evaluate(() => window.pcmMessages), 64, 'worker exceeded unconsumed PCM credit');
  await page.evaluate(async () => { window.flowIterator = window.flowStream[Symbol.asyncIterator](); await window.flowIterator.next(); });
  await page.waitForFunction(() => window.pcmMessages === 65, null, { timeout: 30_000 });
  await page.evaluate(async () => { window.flowStream.cancel(); await window.flowStream.done; });
  await page.evaluate(async () => {
    const stream = window.flowModel.stream('Playback can resume.', { backpressure: true });
    let count = 0;
    for await (const pcm of stream) count += pcm.length;
    if (!count) throw new Error('request after cancellation returned no PCM');
  });
  await page.context().setOffline(true);
  await page.reload();
  const offlineCount = await verifyPlayback();
  await page.evaluate(() => {
    window.sampleCount = 0;
    void window.testPlayer.play('This is a longer sentence to verify that stopping playback interrupts the scheduled audio. '.repeat(10));
    window.cancelContext = window.testPlayer.context;
  });
  await page.waitForFunction(() => window.sampleCount > 0, null, { timeout: 120_000 });
  await page.waitForFunction(() => window.testPlayer.playedSeconds() > 0.1, null, { timeout: 30_000 });
  await page.evaluate(() => window.testPlayer.pause());
  assert.equal(await page.evaluate(() => window.cancelContext.state), 'suspended');
  const pausedAt = await page.evaluate(() => window.testPlayer.playedSeconds());
  await page.waitForTimeout(200);
  assert.equal(await page.evaluate(() => window.testPlayer.playedSeconds()), pausedAt);
  await page.evaluate(() => window.testPlayer.resume());
  assert.equal(await page.evaluate(() => window.cancelContext.state), 'running');
  await page.waitForFunction(previous => window.testPlayer.playedSeconds() > previous, pausedAt, { timeout: 30_000 });
  await page.evaluate(() => window.testPlayer.stop());
  await page.waitForFunction(() => window.cancelContext.state === 'closed');
  assert.equal(await page.evaluate(() => window.testPlayer.sources.size), 0);
  console.log(`Browser Phonon scheduled ${count} samples online and ${offlineCount} offline; bounded buffering, presented clock, pause, resume and cancellation passed`);
} finally {
  await browser.close();
  await new Promise(resolve => server.close(resolve));
}
