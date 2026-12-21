import test from 'node:test';
import assert from 'node:assert/strict';
import { SpeechPlayer } from './speech.js';

test('a late previous sentence callback cannot clear the current word', async () => {
  const originalTimeout = globalThis.setTimeout;
  const originalAudioContext = globalThis.AudioContext;
  const timers = [];
  let context, queued = 0, resolveQueued;
  const allQueued = new Promise(resolve => { resolveQueued = resolve; });
  globalThis.setTimeout = (callback, delay, ...args) => {
    if (delay === 25) { timers.push(() => callback(...args)); return 0; }
    return originalTimeout(callback, delay, ...args);
  };
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() { if (++queued === 2) resolveQueued(); } }; }
  };
  const events = [];
  const model = { sampleRate: 24000, close() {}, async synthesizeAligned() {
    return { pcm: new Float32Array(24000), timing: { ranges: [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 24000 }] } };
  } };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve(model);
  const alignment = { createAligner: async () => ({ close() {} }), onWarning() {}, onWord(segment, word) { events.push([segment.text, word !== null]); } };
  try {
    const playback = player.play([{ text: 'A' }, { text: 'B' }], () => {}, alignment);
    await allQueued;
    assert.equal(timers.length, 2);
    context.currentTime = 0.1;
    timers.shift()();
    await new Promise(resolve => setImmediate(resolve));
    assert.deepEqual(events.at(-1), ['A', true]);
    context.currentTime = 1.1;
    timers.shift()(); // New sentence callback runs before the delayed old one.
    await new Promise(resolve => setImmediate(resolve));
    assert.deepEqual(events.at(-1), ['B', true]);
    timers.shift()(); // Previous sentence wakes after B started.
    await new Promise(resolve => setImmediate(resolve));
    assert.deepEqual(events.at(-1), ['B', true]);
    player.stop();
    await playback;
  } finally {
    player.stop();
    globalThis.setTimeout = originalTimeout;
    globalThis.AudioContext = originalAudioContext;
  }
});

test('a late earlier chunk cannot clear the next word in the same sentence', async () => {
  const originalTimeout = globalThis.setTimeout, originalAudioContext = globalThis.AudioContext;
  const timers = [];
  let context, queued = 0, resolveQueued;
  const allQueued = new Promise(resolve => { resolveQueued = resolve; });
  globalThis.setTimeout = (callback, delay, ...args) => {
    if (delay === 25) { timers.push(() => callback(...args)); return 0; }
    return originalTimeout(callback, delay, ...args);
  };
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() { if (++queued === 2) resolveQueued(); } }; }
  };
  const events = [];
  const model = { sampleRate: 24000, close() {}, streamAligned() { return { cancel() {}, async *[Symbol.asyncIterator]() {
    yield { pcm: new Float32Array(24000), timing: { ranges: [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 24000 }] } };
    yield { pcm: new Float32Array(24000), timing: { ranges: [{ sourceStart: 2, sourceEnd: 3, startFrame: 0, endFrame: 24000 }] } };
  } }; } };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve(model);
  const alignment = { createAligner: async () => ({ close() {} }), onWarning() {}, onWord(_segment, word) { events.push(word?.sourceStart ?? null); } };
  try {
    const playback = player.play([{ text: 'A B' }], () => {}, alignment);
    await allQueued;
    context.currentTime = 0.1;
    timers.shift()();
    await new Promise(resolve => setImmediate(resolve));
    assert.equal(events.at(-1), 0);
    context.currentTime = 1.1;
    timers.shift()();
    await new Promise(resolve => setImmediate(resolve));
    assert.equal(events.at(-1), 2);
    timers.shift()();
    await new Promise(resolve => setImmediate(resolve));
    assert.equal(events.at(-1), 2);
    player.stop();
    await playback;
  } finally {
    player.stop();
    globalThis.setTimeout = originalTimeout;
    globalThis.AudioContext = originalAudioContext;
  }
});

test('completion settles the newest started sentence when timers were throttled', async () => {
  const originalTimeout = globalThis.setTimeout, originalAudioContext = globalThis.AudioContext;
  const timers = [];
  let context, queued = 0, resolveQueued;
  const allQueued = new Promise(resolve => { resolveQueued = resolve; });
  globalThis.setTimeout = (callback, delay, ...args) => {
    if (delay === 25 || delay === 50) { timers.push({ delay, run: () => callback(...args) }); return 0; }
    return originalTimeout(callback, delay, ...args);
  };
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() { if (++queued === 2) resolveQueued(); } }; }
  };
  const model = { sampleRate: 24000, close() {}, async synthesizeAligned() {
    return { pcm: new Float32Array(24000), timing: { ranges: [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 24000 }] } };
  } };
  const segments = [], words = [], status = [];
  const player = new SpeechPlayer(message => status.push(message));
  player.modelPromise = Promise.resolve(model);
  const alignment = { createAligner: async () => ({ close() {} }), onWarning() {}, onWord(segment, word) { words.push([segment.text, word]); } };
  try {
    const playback = player.play([{ text: 'A' }, { text: 'B' }], (_index, segment, start) => segments.push([segment.text, start]), alignment);
    await allQueued;
    await new Promise(resolve => setImmediate(resolve));
    context.currentTime = 3;
    // Completion wakes before both per-chunk timers, as can happen after a
    // tab resumes from timer throttling. No stale intermediate selection.
    const finish = timers.find(timer => timer.delay === 50);
    assert.ok(finish);
    finish.run();
    await playback;
    assert.deepEqual(segments, [['B', 1]]);
    assert.deepEqual(words, [['B', null]]);
    assert.equal(status.at(-1), 'Playback finished.');
    for (const timer of timers.filter(timer => timer.delay === 25)) timer.run();
    await new Promise(resolve => setImmediate(resolve));
    assert.deepEqual(segments, [['B', 1]]);
  } finally {
    player.stop();
    globalThis.setTimeout = originalTimeout;
    globalThis.AudioContext = originalAudioContext;
  }
});
