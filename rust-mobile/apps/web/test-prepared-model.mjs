import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SentenceAudioCache } from './sentence-audio-cache.js';
import { preparedKey, withPreparedAudio } from './prepared-model.js';
import { SpeechPlayer } from './speech.js';

test('Sky generation speed fences retained audio and clears in-flight work', async () => {
  const player = new SpeechPlayer(() => {});
  const oldKey = preparedKey('sky', 'Hello.', true, 105);
  const newKey = preparedKey('sky', 'Hello.', true, 150);
  assert.notEqual(oldKey, newKey);
  assert.equal(player.prepared.put(oldKey, [{ pcm: new Float32Array([0.25]), timing: null }], player.prepared.epoch), true);
  const oldEpoch = player.prepared.epoch;
  assert.equal(player.hasPrepared('sky', 'Hello.'), true);
  let stopped = 0;
  player.workerVoice = { close() { stopped++; } };
  assert.equal(player.setGenerationSpeed(101), false);
  assert.equal(player.hasPrepared('sky', 'Hello.'), true);
  assert.equal(player.setGenerationSpeed(150), true);
  assert.equal(stopped, 1);
  assert.equal(player.hasPrepared('sky', 'Hello.'), false);
  assert.equal(player.prepared.get(oldKey), null);
  assert.equal(player.prepared.put(oldKey, [{ pcm: new Float32Array([0.25]), timing: null }], oldEpoch), false,
    'late output from the old speed must not repopulate the cache');
  let generated = 0;
  const source = { sampleRate: 24_000, stream() { generated++; return { async *[Symbol.asyncIterator]() { yield new Float32Array([0.5]); } }; } };
  const model = withPreparedAudio(source, player.prepared, 'sky', 150);
  for await (const _ of model.stream('Hello.', { signal: new AbortController().signal })) { /* consume */ }
  assert.equal(generated, 1);
});

test('Leokani cache entries separate speed and timing without changing the Sky setting', () => {
  const player = new SpeechPlayer(() => {});
  const text = 'Hello.';
  const normalTimed = preparedKey('leokani', text);
  const normalUntimed = preparedKey('leokani', text, false);
  const fasterTimed = preparedKey('leokani', text, true, 150);
  const fasterUntimed = preparedKey('leokani', text, false, 150);
  assert.equal(new Set([normalTimed, normalUntimed, fasterTimed, fasterUntimed]).size, 4);
  assert.equal(player.generationSpeed('leokani'), 100);
  assert.equal(player.setGenerationSpeed(125, 'sky'), true);
  assert.equal(player.prepared.put(normalTimed, [{ pcm: new Float32Array([0.25]) }], player.prepared.epoch), true);
  const epoch = player.prepared.epoch;
  assert.equal(player.setGenerationSpeed(150, 'leokani'), true);
  assert.equal(player.generationSpeed('sky'), 125);
  assert.equal(player.hasPrepared('leokani', text), false);
  assert.equal(player.prepared.put(normalTimed, [{ pcm: new Float32Array([0.25]) }], epoch), false);
});

test('cancelled shared-model listeners detach without cancelling the shared load', async () => {
  let finish;
  const player = new SpeechPlayer(() => {}), controller = new AbortController(), seen = [];
  player.modelLoading = true;
  player.modelProgress = { file: 'voice', loaded: 1, total: 4 };
  player.modelPromise = new Promise(resolve => { finish = resolve; });
  const pending = player.loadPhonon(value => seen.push(value.loaded), controller.signal);
  assert.deepEqual(seen, [1]);
  assert.equal(player.modelProgressListeners.size, 1);
  controller.abort();
  assert.equal(player.modelProgressListeners.size, 0);
  const model = { sampleRate: 24_000 };
  finish(model);
  assert.equal(await pending, model);
});

test('preparation is reused for playback without a second synthesis', async () => {
  let syntheses = 0, context;
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() {} }; }
  };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24_000, stream() {
    syntheses++;
    return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24_000).fill(0.1); } };
  } });
  const sentence = { chapter: 0, start: 0, text: 'Prepared sentence.' };
  await player.preload([sentence], 'phonon');
  assert.equal(syntheses, 1);
  assert.equal(player.hasPrepared('phonon', sentence.text), true);
  let queuedPlayback, retainedEvents = 0;
  const queued = new Promise(resolve => {
    const playback = player.play([sentence], () => {}, null, 'phonon', { onQueued: resolve, onRetained() { retainedEvents++; } });
    queuedPlayback = playback;
  });
  await queued;
  assert.equal(syntheses, 1);
  context.currentTime = 2;
  await queuedPlayback;
  assert.equal(retainedEvents, 1, 'reused audio is reported as retained for its current chapter');
  let alignmentCalls = 0, alignedPlayback;
  const alignedQueued = new Promise(resolve => {
    alignedPlayback = player.play([sentence], () => {}, {
      createAligner: async () => ({ close() {}, async prepare() {}, async align() {
        alignmentCalls++;
        return [{ sourceStart: 0, sourceEnd: 8, startFrame: 0, endFrame: 24_000 }];
      } }), onWord() {}, onWarning() {}, onWarningClear() {},
    }, 'phonon', { onQueued: resolve });
  });
  await alignedQueued;
  assert.equal(alignmentCalls, 1, 'cached Phonon PCM still receives requested alignment');
  assert.equal(syntheses, 1);
  context.currentTime = 2;
  await alignedPlayback;
  player.clearPrepared();
  assert.equal(player.hasPrepared('phonon', sentence.text), false);
});

test('retained Leokani chunks keep timing and never cross voice or sample-rate boundaries', async () => {
  const cache = new SentenceAudioCache();
  const timing = { ranges: [{ sourceStart: 0, sourceEnd: 2, startFrame: 0, endFrame: 2 }] };
  assert.equal(cache.put(preparedKey('leokani', 'Hi'), [{ pcm: new Float32Array([0.1, 0.2]), timing }], cache.epoch), true);
  let calls = 0;
  const source = { sampleRate: 24_000, streamAligned() { calls++; throw new Error('unexpected'); }, stream() { calls++; throw new Error('unexpected'); } };
  const model = withPreparedAudio(source, cache, 'leokani');
  const aligned = [];
  for await (const part of model.streamAligned('Hi', { signal: new AbortController().signal })) aligned.push(part);
  assert.deepEqual(aligned[0].timing, timing);
  assert.equal(calls, 0);
  assert.throws(() => withPreparedAudio(source, cache, 'phonon').stream('Hi', {}), /unexpected/);
  assert.throws(() => withPreparedAudio({ ...source, sampleRate: 48_000 }, cache, 'leokani').stream('Hi', {}), /unexpected/);
});

test('untimed Leokani audio is reusable only when word timing is not requested', async () => {
  const cache = new SentenceAudioCache();
  const untimedKey = preparedKey('leokani', 'Hi', false);
  assert.notEqual(untimedKey, preparedKey('leokani', 'Hi'));
  assert.equal(cache.put(untimedKey, [{ pcm: new Float32Array([0.1, 0.2]), timing: null }], cache.epoch), true);
  let calls = 0;
  const source = { sampleRate: 24_000, stream() { calls++; throw new Error('unexpected synthesis'); },
    streamAligned() { calls++; return { async *[Symbol.asyncIterator]() { yield { pcm: new Float32Array([0.3]), timing: { ranges: [] } }; } }; } };
  const model = withPreparedAudio(source, cache, 'leokani');
  const raw = [];
  for await (const pcm of model.stream('Hi', { signal: new AbortController().signal })) raw.push(...pcm);
  assert.equal(raw.length, 2);
  assert.equal(calls, 0);
  for await (const _ of model.streamAligned('Hi', { signal: new AbortController().signal })) { /* requires fresh timing */ }
  assert.equal(calls, 1);
  const player = new SpeechPlayer(() => {});
  player.prepared = cache;
  assert.equal(player.hasPrepared('leokani', 'Hi', false), true);
  assert.equal(player.hasPrepared('leokani', 'Hi', true), false);
  const timed = { ranges: [{ sourceStart: 0, sourceEnd: 2, startFrame: 0, endFrame: 1 }], warning: null };
  assert.equal(cache.put(preparedKey('leokani', 'Hi'), [{ pcm: new Float32Array([0.7]), timing: timed }], cache.epoch), true);
  const replay = [];
  for await (const pcm of model.stream('Hi', { signal: new AbortController().signal })) replay.push(...pcm);
  assert.equal(replay.length, 1, 'prefer the timed entry rather than duplicating or degrading it');
  assert.equal(player.hasPrepared('leokani', 'Hi', false), true);
  assert.equal(player.hasPrepared('leokani', 'Hi', true), true);
  assert.notEqual(preparedKey('leokani', 'untimed\0Hi'), untimedKey);
});

test('sentences generated during playback are reused, while incomplete output is not cached', async () => {
  let requests = 0, context, releasePartial;
  const partialGate = new Promise(resolve => { releasePartial = resolve; });
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() {} }; }
  };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24_000, stream(text) {
    requests++;
    return { cancel() {}, async *[Symbol.asyncIterator]() {
      yield new Float32Array(24_000).fill(0.2);
      if (text === 'partial') await partialGate;
    } };
  } });
  const sentence = { chapter: 0, start: 0, text: 'complete' };
  let prepared;
  const ready = new Promise(resolve => {
    prepared = player.play([sentence], () => {}, null, 'phonon', { onRetained: resolve });
  });
  await ready;
  assert.equal(player.hasPrepared('phonon', 'complete'), true);
  context.currentTime = 2;
  await prepared;
  let replay;
  const queued = new Promise(resolve => { replay = player.play([sentence], () => {}, null, 'phonon', { onQueued: resolve }); });
  await queued;
  assert.equal(requests, 1);
  context.currentTime = 2;
  await replay;
  let partial;
  const partialQueued = new Promise(resolve => {
    partial = player.play([{ chapter: 0, start: 1, text: 'partial' }], () => {}, null, 'phonon', { onQueued: resolve });
  });
  await partialQueued;
  player.stop(); releasePartial(); await partial;
  assert.equal(player.hasPrepared('phonon', 'partial'), false);
});

test('synthesize-only prepared wrapper forwards backend cancellation', () => {
  let closed = 0;
  const source = { sampleRate: 24_000, close() { closed++; }, async synthesizeAligned() {} };
  const model = withPreparedAudio(source, new SentenceAudioCache(), 'leokani');
  model.close();
  assert.equal(closed, 1);
  assert.equal(withPreparedAudio({ sampleRate: 24_000, async synthesizeAligned() {} }, new SentenceAudioCache(), 'leokani').close, undefined);
});
