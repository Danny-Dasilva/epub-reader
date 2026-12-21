import test from 'node:test';
import assert from 'node:assert/strict';
import { SpeechPlayer, shouldWaitForQueue, waitForHighlightClock } from './speech.js';

function deferred() {
  let resolve;
  const promise = new Promise(done => { resolve = done; });
  return { promise, resolve };
}

test('paused output lookahead is bounded by audio horizon and source count', () => {
  const running = { currentTime: 10, state: 'running' };
  const paused = { currentTime: 10, state: 'suspended' };
  assert.equal(shouldWaitForQueue(running, 15.1, 1, 24_000, 1), true);
  assert.equal(shouldWaitForQueue(paused, 15.1, 1, 24_000, 1), false);
  assert.equal(shouldWaitForQueue(paused, 97, 1, 24_000, 1), true);
  assert.equal(shouldWaitForQueue(paused, 12, 0.1, 24_000, 256), true);
  assert.equal(shouldWaitForQueue(paused, 12, 0.1, 0, 1), false);
});

test('interrupted output uses a short horizon and bounds fragmented audio sources', () => {
  const interrupted = { currentTime: 10, state: 'interrupted' };
  assert.equal(shouldWaitForQueue(interrupted, 14, 0.5, 24_000, 255), false);
  assert.equal(shouldWaitForQueue(interrupted, 15, 0.5, 24_000, 1), true);
  assert.equal(shouldWaitForQueue(interrupted, 12, 0.1, 24_000, 256), true);
});

for (const aligned of [false, true]) {
  test(`paused ${aligned ? 'aligned' : 'plain'} playback continues bounded preparation without advancing the clock`, async () => {
    const initialQueue = deferred(), allPrepared = deferred();
    let context, prepared = 0;
    globalThis.AudioContext = class extends EventTarget {
      constructor() { super(); this.currentTime = 0; this.state = 'suspended'; this.destination = {}; context = this; }
      async resume() { this.state = 'running'; this.dispatchEvent(new Event('statechange')); }
      async suspend() { this.state = 'suspended'; this.dispatchEvent(new Event('statechange')); }
      async close() { this.state = 'closed'; this.dispatchEvent(new Event('statechange')); }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { return { connect() {}, stop() {}, start() {} }; }
    };
    const player = new SpeechPlayer(() => {});
    player.modelPromise = Promise.resolve({ sampleRate: 24_000, stream() {
      return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24_000); } };
    } });
    const segments = Array.from({ length: 12 }, (_, start) => ({ chapter: 0, start, text: `word ${start}` }));
    const alignment = aligned ? { createAligner: async () => ({ close() {}, async prepare() {}, async align() {
      return [{ sourceStart: 0, sourceEnd: 4, startFrame: 0, endFrame: 24_000 }];
    } }), onWord() {}, onWarning() {}, onWarningClear() {} } : null;
    const playback = player.play(segments, () => {}, alignment, 'phonon', {
      onPrepared() { if (++prepared === 5) initialQueue.resolve(); if (prepared === 12) allPrepared.resolve(); },
    });
    try {
      await initialQueue.promise;
      assert.equal(await player.pause(), true);
      let timeout;
      try { await Promise.race([allPrepared.promise, new Promise((_, reject) => { timeout = setTimeout(() => reject(new Error('paused preparation stalled')), 3000); })]); }
      finally { clearTimeout(timeout); }
      assert.equal(context.currentTime, 0);
      assert.equal(context.state, 'suspended');
      assert.equal(player.hasPrepared('phonon', segments[11].text), true);
      await player.resume();
      context.currentTime = 20;
      await playback;
    } finally { player.stop(); }
  });
}

test('paused preparation parks at the source limit and stop cancels the waiter', async () => {
  const initial = deferred(), atLimit = deferred();
  let context, count = 0;
  globalThis.AudioContext = class extends EventTarget {
    constructor() { super(); this.currentTime = 0; this.state = 'suspended'; this.destination = {}; context = this; }
    async resume() { this.state = 'running'; this.dispatchEvent(new Event('statechange')); }
    async suspend() { this.state = 'suspended'; this.dispatchEvent(new Event('statechange')); }
    async close() { this.state = 'closed'; this.dispatchEvent(new Event('statechange')); }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() {} }; }
  };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24_000, stream() {
    return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(2400); } };
  } });
  const segments = Array.from({ length: 300 }, (_, start) => ({ chapter: 0, start, text: `word ${start}` }));
  const playback = player.play(segments, () => {}, null, 'phonon', {
    onPrepared() { if (++count === 50) initial.resolve(); if (count === 256) atLimit.resolve(); },
  });
  try {
    await initial.promise;
    await player.pause();
    let timeout;
    try { await Promise.race([atLimit.promise, new Promise((_, reject) => { timeout = setTimeout(() => reject(new Error('source limit not reached')), 3000); })]); }
    finally { clearTimeout(timeout); }
    await new Promise(resolve => setTimeout(resolve, 100));
    assert.equal(count, 256);
    assert.equal(context.currentTime, 0);
    player.stop();
    await playback;
  } finally { player.stop(); }
});

test('interrupted fragmented playback parks at the source limit and resumes', async () => {
  const atLimit = deferred(), allPrepared = deferred();
  let context, count = 0;
  globalThis.AudioContext = class extends EventTarget {
    constructor() { super(); this.currentTime = 0; this.state = 'suspended'; this.destination = {}; context = this; }
    async resume() { this.state = 'running'; this.dispatchEvent(new Event('statechange')); }
    async close() { this.state = 'closed'; this.dispatchEvent(new Event('statechange')); }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() {} }; }
  };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24_000, stream() {
    return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(1); } };
  } });
  const segments = Array.from({ length: 300 }, (_, start) => ({ chapter: 0, start, text: `word ${start}` }));
  const playback = player.play(segments, () => {}, null, 'phonon', {
    onPrepared() {
      if (++count === 1) { context.state = 'interrupted'; context.dispatchEvent(new Event('statechange')); }
      if (count === 256) atLimit.resolve();
      if (count === 300) allPrepared.resolve();
    },
  });
  const boundedWait = async promise => {
    let timeout;
    try { await Promise.race([promise, new Promise((_, reject) => { timeout = setTimeout(() => reject(new Error('interrupted queue stalled')), 3000); })]); }
    finally { clearTimeout(timeout); }
  };
  try {
    await boundedWait(atLimit.promise);
    await new Promise(resolve => setTimeout(resolve, 100));
    assert.equal(count, 256);
    assert.equal(context.currentTime, 0);
    context.state = 'running';
    context.dispatchEvent(new Event('statechange'));
    await boundedWait(allPrepared.promise);
  } finally { player.stop(); await playback; }
});

test('paused highlight clock waits for resume without polling and abort wakes it', async () => {
  class FakeContext extends EventTarget { constructor() { super(); this.state = 'suspended'; } }
  const context = new FakeContext(), controller = new AbortController();
  const originalTimeout = globalThis.setTimeout;
  let scheduledTimers = 0;
  globalThis.setTimeout = (...args) => { scheduledTimers++; return originalTimeout(...args); };
  try {
    let resumed = false;
    const waiting = waitForHighlightClock(context, controller.signal).then(() => { resumed = true; });
    await new Promise(resolve => originalTimeout(resolve, 60));
    assert.equal(scheduledTimers, 0);
    assert.equal(resumed, false);
    context.state = 'running';
    context.dispatchEvent(new Event('statechange'));
    await waiting;
    assert.equal(resumed, true);

    context.state = 'suspended';
    const cancelled = waitForHighlightClock(context, controller.signal);
    controller.abort();
    await cancelled;
    assert.equal(scheduledTimers, 0);
  } finally { globalThis.setTimeout = originalTimeout; }
});

test('aligned playback shows consecutive 12.5 ms words at double speed', async t => {
  t.mock.timers.enable({ apis: ['setTimeout', 'Date'] });
  let startTime;
  globalThis.AudioContext = class {
    state = 'suspended';
    get currentTime() { return Date.now() / 1000; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start(time) { startTime = time; } }; }
  };
  const player = new SpeechPlayer(() => {});
  player.setRate(2);
  player.modelPromise = Promise.resolve({ sampleRate: 24_000, stream() {
    return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(4800); } };
  } });
  const ranges = [[0, 1], [2, 4], [5, 8], [9, 12]].map(([sourceStart, sourceEnd], i) => ({
    sourceStart, sourceEnd, startFrame: i * 600, endFrame: (i + 1) * 600,
  }));
  const shown = [];
  let completed = false;
  const playback = player.play('a in the sky', () => {}, {
    createAligner: async () => ({ async align() { return ranges; }, close() {} }),
    onWord(_segment, range) {
      if (range) shown.push({ range, seconds: Date.now() / 1000 - startTime });
    },
    onWarning() {},
  }).finally(() => { completed = true; });
  try {
    for (let i = 0; i < 500 && !completed; i++) {
      t.mock.timers.tick(1);
      await new Promise(resolve => setImmediate(resolve));
    }
    assert.equal(completed, true);
    assert.deepEqual(shown.map(({ range }) => range), ranges);
    for (const { range, seconds } of shown) {
      assert.ok(seconds >= range.startFrame / 48_000 && seconds < range.endFrame / 48_000);
    }
  } finally {
    player.stop();
    t.mock.timers.runAll();
    await playback;
  }
});

for (const fail of [false, true]) {
  test(`paused ${fail ? 'error' : 'normal'} drain stops polling and ${fail ? 'stop cancels it' : 'resume completes it'}`, async () => {
    const queued = deferred(), reports = [];
    let context;
    globalThis.AudioContext = class extends EventTarget {
      constructor() { super(); this.state = 'suspended'; this.currentTime = 0; context = this; }
      async resume() { this.state = 'running'; this.dispatchEvent(new Event('statechange')); }
      async suspend() { this.state = 'suspended'; this.dispatchEvent(new Event('statechange')); }
      async close() { this.state = 'closed'; this.dispatchEvent(new Event('statechange')); }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { return { connect() {}, stop() {}, start() { queued.resolve(); } }; }
    };
    const player = new SpeechPlayer(message => reports.push(message));
    player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
      return { cancel() {}, async *[Symbol.asyncIterator]() {
        yield new Float32Array(24000);
        if (fail) throw new Error('synthetic failure');
      } };
    } });
    const originalTimeout = globalThis.setTimeout;
    let scheduledTimers = 0;
    globalThis.setTimeout = (...args) => { scheduledTimers++; return originalTimeout(...args); };
    try {
      const playback = player.play('hello');
      await queued.promise;
      assert.equal(await player.pause(), true);
      // Allow timers scheduled just before suspension to wake and park.
      await new Promise(resolve => originalTimeout(resolve, 120));
      const parked = scheduledTimers;
      await new Promise(resolve => originalTimeout(resolve, 120));
      assert.equal(scheduledTimers, parked, 'paused audio-clock waits must not schedule recurring timers');
      if (fail) {
        player.stop();
        await playback;
        assert.ok(!reports.some(message => message.startsWith('Playback failed:')));
      } else {
        assert.equal(await player.resume(), true);
        context.currentTime = 2;
        await playback;
        assert.ok(reports.includes('Playback finished.'));
      }
    } finally { player.stop(); globalThis.setTimeout = originalTimeout; }
  });
}

function installAudioContext(firstResumeGate) {
  const instances = [];
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; this.calls = []; instances.push(this); }
    async resume() {
      this.calls.push('resume');
      if (instances.indexOf(this) === 0 && this.calls.length === 1 && firstResumeGate) await firstResumeGate.promise;
      if (this.state === 'closed') throw new Error('closed');
      this.state = 'running';
    }
    async suspend() { this.calls.push('suspend'); if (this.state === 'closed') throw new Error('closed'); this.state = 'suspended'; }
    async close() { this.calls.push('close'); this.state = 'closed'; }
  };
  return instances;
}

function pendingModel() {
  return { sampleRate: 24000, stream(_text, { signal }) {
    return {
      cancel() {},
      async *[Symbol.asyncIterator]() {
        if (!signal.aborted) await new Promise(resolve => signal.addEventListener('abort', resolve, { once: true }));
      },
    };
  } };
}

test('completed Phonon sentence reports generated duration and only real ASR coverage', async () => {
  const completed = deferred(), segment = { chapter: 0, start: 0, text: 'hello' };
  let context;
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() {} }; }
  };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
    return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
  } });
  const alignment = { createAligner: async () => ({ close() {}, async prepare() {}, async align() {
    return [{ sourceStart: 0, sourceEnd: 5, startFrame: 0, endFrame: 24000 }];
  } }), onWord() {}, onWarning() {}, onWarningClear() {} };
  const playback = player.play([segment], () => {}, alignment, 'phonon', {
    onPrepared: (item, info) => completed.resolve({ item, info }),
  });
  const observed = await completed.promise;
  assert.equal(observed.item, segment);
  assert.deepEqual(observed.info, { durationSeconds: 1, asrAligned: true });
  context.currentTime = 2;
  await playback;
});

for (const aligned of [false, true]) {
  test(`played sentence reporting follows the audio clock and cancellation (${aligned ? 'aligned' : 'unaligned'})`, async () => {
    const ready = deferred(), firstPlayed = deferred(), played = [];
    let context, prepared = 0;
    globalThis.AudioContext = class extends EventTarget {
      constructor() { super(); this.state = 'suspended'; this.currentTime = 0; context = this; }
      async resume() { this.state = 'running'; this.dispatchEvent(new Event('statechange')); }
      async suspend() { this.state = 'suspended'; this.dispatchEvent(new Event('statechange')); }
      async close() { this.state = 'closed'; this.dispatchEvent(new Event('statechange')); }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { return { connect() {}, stop() {}, start() {} }; }
    };
    const player = new SpeechPlayer(() => {});
    player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
      return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
    } });
    const segments = ['first', 'second'].map((text, start) => ({ chapter: 0, start, text }));
    const alignment = aligned ? { createAligner: async () => ({ close() {}, async prepare() {}, async align() {
      return [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 24000 }];
    } }), onWord() {}, onWarning() {}, onWarningClear() {} } : null;
    const playback = player.play(segments, () => {}, alignment, 'phonon', {
      onPrepared() { if (++prepared === 2) ready.resolve(); },
      onPlayed(segment) { played.push(segment.start); firstPlayed.resolve(); },
    });
    try {
      await ready.promise;
      await player.pause();
      await new Promise(resolve => setTimeout(resolve, 80));
      assert.deepEqual(played, []);
      await player.resume();
      context.currentTime = 1.1;
      await firstPlayed.promise;
      assert.deepEqual(played, [0]);
      player.stop();
      context.currentTime = 3;
      await playback;
      await new Promise(resolve => setTimeout(resolve, 70));
      assert.deepEqual(played, [0]);
    } finally { player.stop(); }
  });
}

test('a muted session fails closed when the browser cannot provide gain control', async () => {
  const reports = [];
  let context;
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
  };
  const player = new SpeechPlayer(message => reports.push(message));
  assert.equal(player.setVolume(0), true);
  await player.play('must not play at full volume');
  assert.equal(context.state, 'closed');
  assert.ok(reports.some(message => message.includes('Volume control is unavailable')));
});

for (const aligned of [false, true]) {
  test(`invalid model PCM is rejected and earlier ${aligned ? 'aligned' : 'default'} audio drains`, async () => {
    const queued = deferred(), copied = [], reports = [];
    let context;
    globalThis.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; context = this; }
      async resume() { this.state = 'running'; }
      async close() { this.state = 'closed'; }
      createBuffer(_channels, length, rate) {
        return { duration: length / rate, copyToChannel(samples) { copied.push(...samples); } };
      }
      createBufferSource() { return { connect() {}, stop() {}, start() { queued.resolve(); } }; }
    };
    const player = new SpeechPlayer(message => reports.push(message));
    player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
      return { cancel() {}, async *[Symbol.asyncIterator]() {
        yield new Float32Array([0.25, -0.5]);
        yield new Float32Array([0.75, NaN]);
      } };
    } });
    const alignment = aligned ? { createAligner: async () => ({ close() {}, async align() {
      throw new Error('partial audio must not be aligned');
    } }), onWord() {}, onWarning() {} } : null;
    const playback = player.play('hello', () => {}, alignment);
    await queued.promise;
    await new Promise(resolve => setTimeout(resolve, 60));
    assert.deepEqual(copied, [0.25, -0.5]);
    assert.ok(!reports.some(message => message.includes('Playback failed')));
    context.currentTime = 1;
    await playback;
    assert.ok(reports.includes('Playback failed: Speech synthesis produced invalid audio'));
    assert.equal(context.state, 'closed');
  });
}

test('unaligned partial speech warns only when its audio reaches the render clock', async () => {
  const queued = deferred(), warnings = [], reports = [], presented = [], preparation = [];
  let context;
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, stop() {}, start() { queued.resolve(); } }; }
  };
  const player = new SpeechPlayer(message => reports.push(message));
  player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
    return { cancel() {}, async *[Symbol.asyncIterator]() {
      yield new Float32Array(24000);
      throw new Error('synthesis failed');
    } };
  } });
  const segment = { chapter: 0, start: 0, text: 'partial sentence' };
  const playback = player.play([segment], (_index, item) => presented.push(item), {
    createAligner: async () => ({ async prepare() {}, close() {}, async align() { throw new Error('partial speech must not be aligned'); } }),
    onWord() {}, onWarning(message) { warnings.push(message); },
  }, 'phonon', { onPreparing: () => preparation.push('preparing'), onPreparationStopped: () => preparation.push('stopped') });
  await queued.promise;
  await new Promise(resolve => setTimeout(resolve, 60));
  assert.deepEqual(preparation, ['preparing', 'stopped']);
  assert.deepEqual(warnings, []);
  assert.deepEqual(presented, []);
  assert.ok(!reports.some(message => message.includes('Playback failed')));
  context.currentTime = 0.1;
  await new Promise(resolve => setTimeout(resolve, 80));
  assert.deepEqual(presented, [segment]);
  assert.deepEqual(warnings, ['Word highlighting unavailable for incomplete speech.']);
  assert.ok(!reports.some(message => message.includes('Playback failed')));
  context.currentTime = 1.1;
  await playback;
  assert.ok(reports.includes('Playback failed: synthesis failed'));
});

test('rapid controls wait for initial resume and apply in order', async () => {
  const gate = deferred(), contexts = installAudioContext(gate);
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve(pendingModel());
  const playback = player.play('hello');
  const paused = player.pause();
  const resumed = player.resume();
  assert.deepEqual(contexts[0].calls, ['resume']);
  gate.resolve();
  assert.equal(await paused, true);
  assert.equal(await resumed, true);
  assert.deepEqual(contexts[0].calls.slice(0, 3), ['resume', 'suspend', 'resume']);
  assert.equal(player.isRunning(), true);
  player.stop();
  await playback;
});

test('a stale pending control cannot suspend a replacement context', async () => {
  const gate = deferred(), contexts = installAudioContext(gate);
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve(pendingModel());
  const oldPlayback = player.play('old');
  const stalePause = player.pause();
  player.stop();
  const newPlayback = player.play('new');
  gate.resolve();
  assert.equal(await stalePause, false);
  await oldPlayback;
  assert.equal(contexts[1].state, 'running');
  assert.equal(contexts[1].calls.includes('suspend'), false);
  contexts[1].state = 'interrupted';
  assert.equal(await player.resume(), true);
  player.stop();
  await newPlayback;
});

test('cancellation does not request the next lazy chapter', async () => {
  installAudioContext();
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve(pendingModel());
  let firstRequested = false, nextRequested = false;
  function* chapters() {
    firstRequested = true;
    yield { chapter: 4, start: 2, text: 'first' };
    nextRequested = true;
    yield { chapter: 5, start: 0, text: 'next' };
  }
  const playback = player.play(chapters());
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(firstRequested, true);
  assert.equal(nextRequested, false);
  player.stop();
  await playback;
  assert.equal(nextRequested, false);
});

test('a delayed segment callback cannot move progress back to audio that already ended', async () => {
  const queued = deferred(), release = deferred(), observed = [];
  let context;
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; this.started = 0; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() {
      const owner = this;
      return { connect() {}, stop() {}, start() { if (++owner.started === 2) queued.resolve(); } };
    }
  };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24, stream(text) {
    return { cancel() {}, async *[Symbol.asyncIterator]() {
      yield new Float32Array(24);
      if (text === 'second') await release.promise;
    } };
  } });
  const playback = player.play(['first', 'second'], (_index, segment) => observed.push(segment));
  await queued.promise;
  context.currentTime = 1.55; // first has ended; second is currently playing
  await new Promise(resolve => setTimeout(resolve, 80));
  assert.deepEqual(observed, ['second']);
  player.stop();
  release.resolve();
  await playback;
});

for (const aligned of [false, true]) {
  test(`chapter cutoff mutes queued ${aligned ? 'aligned' : 'default'} audio and preserves a restart checkpoint`, async () => {
    const queued = deferred(), started = [], cuts = [], observed = [], played = [], gainEvents = [];
    let context;
    globalThis.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; context = this; }
      async resume() { this.state = 'running'; }
      async close() { this.state = 'closed'; }
      createGain() { return { connect() {}, disconnect() {}, gain: {
        cancelScheduledValues(at) { gainEvents.push(['cancel', at]); },
        setValueAtTime(value, at) { gainEvents.push([value, at]); },
      } }; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { return { connect() {}, stop() {}, start(at) {
        started.push(at); if (started.length === 2) queued.resolve();
      } }; }
    };
    const player = new SpeechPlayer(() => {});
    player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
      return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
    } });
    const first = { chapter: 0, start: 0, text: 'first' }, next = { chapter: 2, start: 4, text: 'next' };
    const alignment = aligned ? { createAligner: async () => ({ async prepare() {}, async align() { return []; }, close() {} }),
      onWord() {}, onWarning() {} } : null;
    const playback = player.play([first, next], (_index, segment) => observed.push(segment), alignment, 'phonon', {
      onPlayed: segment => played.push(segment),
    });
    assert.equal(player.armChapterSleep(0, (checkpoint, error) => { cuts.push({ checkpoint, error }); player.stop(); }), true);
    await queued.promise;
    assert.ok(gainEvents.some(([value, at]) => value === 0 && at === started[1]));
    context.currentTime = started[1];
    assert.equal(player.checkChapterSleep(), true);
    await playback;
    assert.deepEqual(cuts, [{ checkpoint: { chapter: 2, start: 4 }, error: null }]);
    assert.deepEqual(played, [first], 'the completed chapter is settled before the cutoff stops playback');
    assert.ok(!observed.includes(next));
    assert.equal(context.state, 'closed');
  });
}

for (const aligned of [false, true]) {
  for (const nextFails of [false, true]) {
    test(`chapter sleep uses the previous audio end when next ${aligned ? 'aligned' : 'default'} synthesis ${nextFails ? 'fails' : 'is slow'}`, async () => {
      const nextStarted = deferred(), cuts = [], reports = [];
      let context;
      globalThis.AudioContext = class {
        constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.gainEvents = []; context = this; }
        async resume() { this.state = 'running'; }
        async close() { this.state = 'closed'; }
        createGain() { const owner = this; return { connect() {}, disconnect() {}, gain: {
          cancelScheduledValues() {}, setValueAtTime(value, at) { owner.gainEvents.push([value, at]); },
        } }; }
        createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
        createBufferSource() { return { connect() {}, stop() {}, start() {} }; }
      };
      const player = new SpeechPlayer(message => reports.push(message));
      player.modelPromise = Promise.resolve({ sampleRate: 24000, stream(text, { signal }) {
        return { cancel() {}, async *[Symbol.asyncIterator]() {
          if (text === 'first') { yield new Float32Array(24000); return; }
          nextStarted.resolve();
          if (nextFails) throw new Error('future synthesis failed');
          if (!signal.aborted) await new Promise(resolve => signal.addEventListener('abort', resolve, { once: true }));
        } };
      } });
      const first = { chapter: 0, start: 0, text: 'first' };
      const next = { chapter: 2, start: 4, text: 'next' };
      const alignment = aligned ? { createAligner: async () => ({ async prepare() {}, async align() { return []; }, close() {} }),
        onWord() {}, onWarning() {} } : null;
      const playback = player.play([first, { chapter: 1, start: 0, text: '' }, next], () => {}, alignment);
      assert.equal(player.armChapterSleep(0, (checkpoint, error) => { cuts.push({ checkpoint, error }); player.stop(); }), true);
      await nextStarted.promise;
      // No PCM for the next chapter exists, but the prior audio's end is known.
      assert.ok(context.gainEvents.some(([value, at]) => value === 0 && Math.abs(at - 1.05) < 1e-9));
      context.currentTime = 1.05;
      assert.equal(player.checkChapterSleep(), true);
      await playback;
      assert.deepEqual(cuts, [{ checkpoint: { chapter: 2, start: 4 }, error: null }]);
      assert.ok(!reports.some(message => message.includes('future synthesis failed')));
    });
  }
}

test('alignment preparation overlaps synthesis and is closed on cancellation', async () => {
  installAudioContext();
  const synthStarted = deferred(), prepareStarted = deferred(), finish = deferred();
  let closed = false, prepareSignal;
  const aligner = { async prepare({ signal }) { prepareSignal = signal; prepareStarted.resolve(); await finish.promise; },
    close() { closed = true; } };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24000, stream(_text, { signal }) {
    return { cancel() {}, async *[Symbol.asyncIterator]() {
      synthStarted.resolve();
      if (!signal.aborted) await new Promise(resolve => signal.addEventListener('abort', resolve, { once: true }));
    } };
  } });
  const playback = player.play('hello', () => {}, { createAligner: async () => aligner, onWord() {}, onWarning() {} });
  await Promise.all([synthStarted.promise, prepareStarted.promise]);
  assert.equal(prepareSignal.aborted, false);
  player.stop();
  finish.resolve();
  await playback;
  assert.equal(prepareSignal.aborted, true);
  assert.equal(closed, true);
});

test('failed early alignment preparation still plays the generated samples', async () => {
  const pcm = new Float32Array([0.1, -0.2, 0.3]), played = [], warnings = [];
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) {
      return { duration: length / rate, copyToChannel(samples) { played.push(...samples); } };
    }
    createBufferSource() {
      const context = this;
      return { connect() {}, stop() {}, start(at) { context.currentTime = at + this.buffer.duration + 1; } };
    }
  };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
    return { cancel() {}, async *[Symbol.asyncIterator]() { yield pcm; } };
  } });
  await player.play('hello', () => {}, { createAligner: async () => ({
    async prepare() { throw new Error('model unavailable'); }, close() {},
  }), onWord() {}, onWarning(message) { warnings.push(message); } });
  assert.deepEqual(played, [...pcm]);
  // This fake clock skips past the entire buffer before the callback wakes.
  // An already-ended sentence must not publish a stale warning.
  assert.deepEqual(warnings, []);
});

test('alignment warnings follow presented sentences rather than synthesis lookahead', async () => {
  const queued = deferred(), warnings = [], presented = [];
  let context;
  globalThis.AudioContext = class {
    constructor() { this.state = 'suspended'; this.currentTime = 0; this.count = 0; context = this; }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
    createBufferSource() {
      const owner = this;
      return { connect() {}, stop() {}, start() { if (++owner.count === 3) queued.resolve(); } };
    }
  };
  const player = new SpeechPlayer(() => {});
  player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
    return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
  } });
  const segments = ['first', 'bad', 'third'].map((text, start) => ({ chapter: 0, start, text }));
  const playback = player.play(segments, (_index, segment) => presented.push(segment.text), {
    createAligner: async () => ({ async align(text) {
      if (text === 'bad') throw new Error('unsupported transcript');
      return [];
    }, close() {} }),
    onWord() {}, onWarning(warning) { warnings.push(warning); }, onWarningClear() { warnings.push(null); },
  });
  await queued.promise;
  assert.deepEqual(warnings, []);
  for (const [time, expected] of [[0.1, 1], [1.1, 2], [2.1, 3]]) {
    context.currentTime = time;
    for (let i = 0; warnings.length < expected && i < 20; i++) await new Promise(resolve => setTimeout(resolve, 10));
    assert.equal(warnings.length, expected);
  }
  assert.deepEqual(presented, ['first', 'bad', 'third']);
  assert.deepEqual(warnings, [null, 'Word highlighting unavailable: unsupported transcript', null]);
  context.currentTime = 4;
  await playback;
});

for (const aligned of [false, true]) {
  test(`a paused ${aligned ? 'aligned' : 'default'} stream reports a pre-audio failure without waiting for silence`, async () => {
    const contexts = installAudioContext(), ready = deferred(), release = deferred(), reports = [];
    const player = new SpeechPlayer(message => reports.push(message));
    player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
      return { cancel() {}, async *[Symbol.asyncIterator]() {
        ready.resolve();
        await release.promise;
        throw new Error('voice failed before audio');
      } };
    } });
    const alignment = aligned ? { createAligner: async () => { throw new Error('not reached'); },
      onWord() {}, onWarning() {} } : null;
    const playback = player.play('hello', () => {}, alignment);
    await ready.promise;
    assert.equal(await player.pause(), true);
    release.resolve();
    const finished = await Promise.race([playback.then(() => true), new Promise(resolve => setTimeout(() => resolve(false), 250))]);
    if (!finished) player.stop(); // avoid leaving the regression test running
    await playback;
    assert.equal(finished, true, 'failure must not wait for an unscheduled audio buffer');
    assert.ok(reports.includes('Playback failed: voice failed before audio'));
    assert.equal(contexts[0].state, 'closed');
  });
}
