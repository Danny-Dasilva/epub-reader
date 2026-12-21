import test from 'node:test';
import assert from 'node:assert/strict';
import { SpeechPlayer, shouldWaitForQueue } from './speech.js';

for (const aligned of [false, true]) {
  test(`2x ${aligned ? 'aligned' : 'plain'} playback schedules source time and word frames at the selected rate`, async () => {
    let context, ready;
    const prepared = new Promise(resolve => { ready = resolve; });
    const words = [];
    globalThis.AudioContext = class extends EventTarget {
      constructor() { super(); context = this; this.currentTime = 0; this.state = 'suspended'; this.destination = {}; this.starts = []; }
      async resume() { this.state = 'running'; this.dispatchEvent(new Event('statechange')); }
      async close() { this.state = 'closed'; this.dispatchEvent(new Event('statechange')); }
      createBuffer(_channels, length, sampleRate) { return { duration: length / sampleRate, copyToChannel() {} }; }
      createBufferSource() {
        const owner = this;
        return { playbackRate: { value: 1 }, connect() {}, stop() {}, start(time) { owner.starts.push({ time, rate: this.playbackRate.value }); } };
      }
    };
    const player = new SpeechPlayer(() => {});
    assert.equal(player.setRate(2), true);
    assert.equal(player.setRate(3), false);
    player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
      return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
    } });
    const alignment = aligned ? { createAligner: async () => ({ close() {}, async prepare() {}, async align() {
      return [ { sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 12000 },
        { sourceStart: 2, sourceEnd: 3, startFrame: 12000, endFrame: 24000 } ];
    } }), onWord(_segment, range) { if (range) words.push(range.sourceStart); }, onWarning() {}, onWarningClear() {} } : null;
    const segments = [{ chapter: 0, start: 0, text: 'a b' }, { chapter: 0, start: 1, text: 'c d' }];
    let count = 0;
    const playback = player.play(segments, () => {}, alignment, 'phonon', { onPrepared() { if (++count === 2) ready(); } });
    try {
      await prepared;
      assert.deepEqual(context.starts.map(item => item.rate), [1, 1]);
      assert.ok(Math.abs(context.starts[1].time - context.starts[0].time - 0.5) < 1e-8);
      if (aligned) {
        context.currentTime = 0.31;
        await new Promise(resolve => setTimeout(resolve, 70));
        assert.equal(words.at(-1), 2);
      }
    } finally { player.stop(); await playback; }
  });
}

test('paused PCM horizon accounts for both source and output audio', () => {
  const paused = { state: 'suspended', currentTime: 0 };
  assert.equal(shouldWaitForQueue(paused, 29, 0.5, 24000, 1, 2), true);
  assert.equal(shouldWaitForQueue(paused, 28, 0.5, 24000, 1, 2), false);
});

for (const aligned of [false, true]) {
  for (const paused of [false, true]) {
    test(`live speed change preserves queued ${aligned ? 'aligned' : 'plain'} audio while ${paused ? 'paused' : 'playing'}`, async () => {
      let context, ready;
      const prepared = new Promise(resolve => { ready = resolve; });
      const words = [], cuts = [], played = [];
      globalThis.AudioContext = class extends EventTarget {
        constructor() { super(); context = this; this.currentTime = 0; this.state = 'suspended'; this.destination = {}; this.starts = []; this.gainEvents = []; }
        async resume() { this.state = 'running'; this.dispatchEvent(new Event('statechange')); }
        async suspend() { this.state = 'suspended'; this.dispatchEvent(new Event('statechange')); }
        async close() { this.state = 'closed'; this.dispatchEvent(new Event('statechange')); }
        createGain() { const owner = this; return { connect() {}, disconnect() {}, gain: {
          value: 1, setValueAtTime(value, time) { owner.gainEvents.push({ value, time }); },
          cancelScheduledValues(time) { owner.gainEvents = owner.gainEvents.filter(item => item.time < time); },
        } }; }
        createBuffer(_channels, length, sampleRate) { return { duration: length / sampleRate, copyToChannel() {} }; }
        createBufferSource() { const owner = this; return { playbackRate: { value: 1 }, connect() {},
          stop() { this.stopped = true; }, start(time, offset = 0) { owner.starts.push({ source: this, time, offset, rate: this.playbackRate.value }); },
        }; }
      };
      const player = new SpeechPlayer(() => {});
      player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
        return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
      } });
      const alignment = aligned ? { createAligner: async () => ({ close() {}, async prepare() {}, async align() {
        return [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 12000 },
          { sourceStart: 2, sourceEnd: 3, startFrame: 12000, endFrame: 24000 }];
      } }), onWord(_segment, range) { if (range) words.push(range.sourceStart); }, onWarning() {}, onWarningClear() {} } : null;
      let count = 0;
      const playback = player.play([{ chapter: 0, start: 0, text: 'a b' }, { chapter: 1, start: 0, text: 'c d' }],
        () => {}, alignment, 'phonon', { onPrepared() { if (++count === 2) ready(); }, onPlayed(segment) { played.push(segment.chapter); } });
      try {
        await prepared;
        assert.equal(player.armChapterSleep(0, checkpoint => cuts.push(checkpoint)), true);
        context.currentTime = 0.3;
        if (paused) assert.equal(await player.pause(), true);
        const initial = context.starts.slice();
        assert.equal(player.setRate(2), true);
        assert.equal(context.state, paused ? 'suspended' : 'running');
        assert.equal(context.starts.length, 4);
        assert.ok(initial.every(item => item.source.stopped));
        assert.ok(Math.abs(context.starts[2].offset - 0.125) < 1e-8);
        assert.ok(Math.abs(context.starts[2].time - 0.3) < 1e-8);
        assert.ok(Math.abs(context.starts[3].time - 0.675) < 1e-8);
        assert.ok(Math.abs(context.gainEvents.at(-1).time - 0.675) < 1e-8);
        assert.equal(context.gainEvents.at(-1).value, 0);
        assert.equal(player.setRate(1.25), true);
        assert.ok(Math.abs(context.starts.at(-2).offset - 0.20) < 1e-8);
        assert.equal(player.setRate(2), true);
        assert.ok(Math.abs(context.gainEvents.at(-1).time - 0.675) < 1e-8);
        if (paused) assert.equal(await player.resume(), true);
        context.currentTime = 0.46;
        assert.ok(Math.abs(player.playedSeconds() - 0.41) < 1e-8);
        assert.ok(Math.abs(player.playedSourceSeconds() - 0.57) < 1e-8);
        await new Promise(resolve => setTimeout(resolve, 80));
        if (aligned) assert.equal(words.at(-1), 2);
        context.currentTime = context.gainEvents.at(-1).time;
        assert.equal(player.checkChapterSleep(), true);
        assert.deepEqual(cuts, [{ chapter: 1, start: 0 }]);
        assert.deepEqual(played, [0]);
      } finally { player.stop(); await playback; }
    });
  }
}

test('a source replacement failure stops playback and reports an error', async () => {
  let context, ready;
  const queued = new Promise(resolve => { ready = resolve; });
  const reports = [];
  globalThis.AudioContext = class extends EventTarget {
    constructor() { super(); context = this; this.currentTime = 0; this.state = 'suspended'; this.destination = {}; this.created = 0; }
    async resume() { this.state = 'running'; this.dispatchEvent(new Event('statechange')); }
    async close() { this.state = 'closed'; this.dispatchEvent(new Event('statechange')); }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() {
      if (++this.created > 1) throw new Error('test source failure');
      return { playbackRate: { value: 1 }, connect() {}, stop() {}, start() {} };
    }
  };
  const player = new SpeechPlayer(message => reports.push(message));
  player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
    return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
  } });
  const playback = player.play([{ chapter: 0, start: 0, text: 'One.' }], () => {}, null, 'phonon', { onQueued: ready });
  try {
    await queued;
    context.currentTime = 0.2;
    assert.equal(player.setRate(2), false);
    assert.equal(player.rate, 1);
    assert.equal(player.isRunning(), false);
    assert.match(reports.at(-1), /^Playback failed: test source failure/);
  } finally { player.stop(); await playback; }
});
