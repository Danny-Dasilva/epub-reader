import test from 'node:test';
import assert from 'node:assert/strict';
import { SpeechPlayer } from './speech.js';

test('chapter sleep uses the end of every streamed chunk and retains next-chapter checkpoint', async () => {
  const original = globalThis.AudioContext;
  let context, queued = 0, allQueued;
  const ready = new Promise(resolve => { allQueued = resolve; });
  globalThis.AudioContext = class {
    constructor() { context = this; this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.events = []; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createGain() { const owner = this; return { connect() {}, disconnect() {}, gain: {
      setValueAtTime(value, at) { owner.events.push({ value, at }); }, cancelScheduledValues() {},
    } }; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() { if (++queued === 3) allQueued(); } }; }
  };
  const model = { sampleRate: 24000, close() {}, streamAligned(text) { return { cancel() {}, async *[Symbol.asyncIterator]() {
    for (let i = 0; i < (text === 'A' ? 2 : 1); i++) yield { pcm: new Float32Array(2400), timing: { ranges: [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 2400 }], warning: null } };
  } }; } };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve(model);
  const cuts = [];
  const played = [];
  const alignment = { createAligner: async () => ({ close() {} }), onWarning() {}, onWord() {} };
  try {
    const playback = player.play([{ chapter: 0, start: 0, text: 'A' }, { chapter: 1, start: 0, text: 'B' }], () => {}, alignment, 'phonon', { onPlayed: segment => played.push(segment.chapter) });
    assert.equal(player.armChapterSleep(0, checkpoint => { cuts.push(checkpoint); player.stop(); }), true);
    await ready;
    const mute = context.events.find(event => event.value === 0);
    assert.ok(mute && Math.abs(mute.at - 0.25) < 1e-9, `expected cutoff after both chunks, got ${JSON.stringify(mute)}`);
    context.currentTime = mute.at + 1;
    player.checkChapterSleep();
    assert.equal(cuts.length, 1);
    assert.equal(cuts[0].chapter, 1);
    assert.deepEqual(played, [0], 'a delayed cutoff must not mark muted next-chapter PCM as played');
    await playback;
  } finally { player.stop(); globalThis.AudioContext = original; }
});
