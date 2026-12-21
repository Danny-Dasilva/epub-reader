import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SentenceAudioCache } from './sentence-audio-cache.js';
import { SentencePreloader } from './sentence-preloader.js';
import { SpeechPlayer } from './speech.js';

const segment = key => ({ key, text: key });
const chunk = (...samples) => ({ pcm: new Float32Array(samples) });

test('chapter preparation rotates at the original reader’s device-memory limits', async t => {
  const navigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  t.after(() => {
    if (navigator) Object.defineProperty(globalThis, 'navigator', navigator);
    else delete globalThis.navigator;
  });
  const chapter = Array.from({ length: 121 }, (_, index) => segment(String(index)));
  for (const [deviceMemory, limit] of [[2, 50], [4, 100], [undefined, 100]]) {
    Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { deviceMemory } });
    const { prepared } = new SpeechPlayer(() => {});
    const preloader = new SentencePreloader(prepared, async function* () { yield chunk(0.1); });
    await preloader.start(chapter, () => {}, 10);
    const protectedStart = chapter.slice(0, 10);
    const latest = chapter.slice(-(limit - protectedStart.length));
    assert.deepEqual([...prepared.entries.keys()], [...protectedStart, ...latest].map(({ key }) => key));
    assert.equal(prepared.bytes, limit * Float32Array.BYTES_PER_ELEMENT);
  }
});

test('prepares sequentially and stops at the memory bound without evicting earlier audio', async () => {
  const cache = new SentenceAudioCache(12), states = [];
  const preloader = new SentencePreloader(cache, async function* () { yield chunk(0.1, 0.2); });
  await preloader.start([segment('one'), segment('two')], state => states.push(state.phase));
  assert.deepEqual(states, ['preparing', 'retained', 'preparing', 'full', 'stopped']);
  assert.ok(cache.get('one'));
  assert.equal(cache.get('two'), null);
  assert.equal(cache.bytes, 8);
});

test('a single oversized sentence does not prevent preparation of its successors', async () => {
  const cache = new SentenceAudioCache(8), states = [];
  const preloader = new SentencePreloader(cache, async function* ({ key }) {
    yield key === 'large' ? chunk(0.1, 0.2, 0.3) : chunk(0.1);
  });
  await preloader.start([segment('large'), segment('later')], state => states.push(state.phase));
  assert.deepEqual(states, ['preparing', 'too-large', 'preparing', 'retained', 'stopped']);
  assert.equal(cache.bytes, 4);
  assert.ok(cache.get('later'));
});

test('continues through a one-shot chapter while protecting the first sentences', async () => {
  const cache = new SentenceAudioCache(12);
  const retained = [];
  const preloader = new SentencePreloader(cache, async function* () { yield chunk(0.1); });
  function* chapter() { for (const key of ['1', '2', '3', '4', '5']) yield segment(key); }
  await preloader.start(chapter(), state => { if (state.phase === 'retained') retained.push(state.segment.key); }, 2);
  assert.deepEqual(retained, ['1', '2', '3', '4', '5']);
  assert.deepEqual([...cache.entries.keys()], ['1', '2', '5']);
  assert.equal(cache.bytes, 12);
});

test('audio before the saved position uses spare space without replacing the upcoming tail', async () => {
  const cache = new SentenceAudioCache(16);
  const states = [];
  const preloader = new SentencePreloader(cache, async function* () { yield chunk(0.1); });
  const forward = ['selected', 'next', 'last'].map(segment);
  const earlier = ['first', 'second'].map(key => ({ ...segment(key), spareCapacityOnly: true }));
  await preloader.start([...forward, ...earlier], state => states.push(state.phase), 2);
  assert.deepEqual([...cache.entries.keys()], ['selected', 'next', 'last', 'first']);
  assert.equal(cache.bytes, 16);
  assert.deepEqual(states.slice(-3), ['preparing', 'full', 'stopped']);
});

test('saves earlier audio when live capacity runs out and counts it on reopen', async () => {
  const records = new Map();
  const storage = {
    read: async key => records.get(key) ?? null,
    save: async (key, { chunks }, { evict }) => {
      assert.equal(evict, key === 'selected' || key === 'next');
      records.set(key, chunks);
      // Simulate a concurrent tab writing the second earlier sentence.
      return key !== 'second';
    },
  };
  const chapter = ['selected', 'next', 'first', 'second'].map((key, index) => ({
    ...segment(key), spareCapacityOnly: index >= 2,
  }));
  for (const reopen of [false, true]) {
    const cache = new SentenceAudioCache(8), saved = [];
    const preloader = new SentencePreloader(cache, async function* () {
      assert.equal(reopen, false, 'a warm preloader must use the stored PCM');
      yield chunk(0.1);
    }, null, storage);
    await preloader.start(chapter, state => {
      if (state.phase === 'saved') saved.push(state.segment.key);
    }, 2);
    assert.deepEqual([...cache.entries.keys()], ['selected', 'next']);
    assert.deepEqual(saved, ['first', 'second']);
    assert.deepEqual([...records.keys()], ['selected', 'next', 'first', 'second']);
  }
});

test('refines saved audio without replacing the working cache and observes a competing alignment', async () => {
  const cache = new SentenceAudioCache(1024, 1);
  const chapter = [segment('selected'), { ...segment('earlier'), spareCapacityOnly: true }];
  const ranges = [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 2 }];
  const records = new Map();
  const aligned = [];
  const preloader = new SentencePreloader(cache, async function* () { yield chunk(0.1, 0.2); },
    async (item, _signal, source) => source.retainAsr(item.key, source.get(item.key), ranges), {
      read: async key => records.get(key) ?? null,
      save: async (key, entry, { evict }) => {
        if (entry.asr) assert.equal(evict, false);
        records.set(key, structuredClone(entry));
        return !(key === 'earlier' && entry.asr);
      },
    });
  await preloader.start(chapter, state => {
    if (state.phase === 'aligned') aligned.push(state.segment.key);
  }, 1);
  assert.deepEqual(aligned, ['selected', 'earlier']);
  assert.deepEqual(cache.get('selected').asr, ranges);
  assert.equal(cache.get('earlier'), null);
  assert.deepEqual(records.get('earlier').asr, ranges);
  assert.deepEqual(records.get('earlier').chunks[0].pcm, new Float32Array([0.1, 0.2]));
});

test('cancellation and cache reset cannot retain an in-flight partial sentence', async () => {
  let release;
  const gate = new Promise(resolve => { release = resolve; });
  const cache = new SentenceAudioCache(), states = [];
  const preloader = new SentencePreloader(cache, async function* () { yield chunk(0.1); await gate; yield chunk(0.2); });
  const running = preloader.start([segment('old')], state => states.push(state.phase));
  await new Promise(resolve => setTimeout(resolve, 0));
  preloader.cancel(); cache.clear(); release();
  await running;
  assert.deepEqual(states, ['preparing']);
  assert.equal(cache.get('old'), null);
});

test('synthesis failure reports an error and never retains partial PCM', async () => {
  const cache = new SentenceAudioCache(), states = [];
  const preloader = new SentencePreloader(cache, async function* () { yield chunk(0.1); throw new Error('failed'); });
  await preloader.start([segment('bad'), segment('later')], state => states.push(state.phase));
  assert.deepEqual(states, ['preparing', 'error', 'stopped']);
  assert.equal(cache.get('bad'), null);
});

test('continues after a sentence produces no speech and refines the playable tail', async () => {
  const cache = new SentenceAudioCache(), states = [], refined = [];
  const preloader = new SentencePreloader(cache, async function* (item) {
    if (item.key === 'empty') return;
    yield chunk(0.1, 0.2);
    if (item.key === 'bad') throw new Error('no pronounceable text');
  }, async item => { refined.push(item.key); return true; });
  await preloader.start(['bad', 'empty', 'ready'].map(segment), state => states.push([state.phase, state.segment?.key]));
  assert.deepEqual(states, [
    ['preparing', 'bad'], ['unavailable', 'bad'], ['preparing', 'empty'], ['unavailable', 'empty'],
    ['preparing', 'ready'], ['retained', 'ready'], ['aligned', 'ready'], ['stopped', undefined],
  ]);
  assert.equal(cache.bytes, 8);
  assert.deepEqual([...cache.entries.keys()], ['ready']);
  assert.deepEqual(refined, ['ready']);
});

test('prepares PCM before optional alignment and suppresses refinement from a cancelled job', async () => {
  const cache = new SentenceAudioCache(), states = [];
  const refinementStarted = Promise.withResolvers(), releaseRefinement = Promise.withResolvers();
  const preloader = new SentencePreloader(cache, async function* () { yield chunk(0.1); }, async () => {
    refinementStarted.resolve();
    await releaseRefinement.promise;
    return true;
  });
  const running = preloader.start([segment('one'), segment('two')], state => states.push(state.phase));
  await refinementStarted.promise;
  assert.ok(cache.get('one') && cache.get('two'));
  assert.deepEqual(states, ['preparing', 'retained', 'preparing', 'retained']);
  preloader.cancel();
  releaseRefinement.resolve();
  await running;
  assert.equal(states.includes('aligned'), false);
});

test('a replacement job is not cleared or populated by a late old job', async () => {
  let release;
  const gate = new Promise(resolve => { release = resolve; });
  const cache = new SentenceAudioCache(), states = [];
  const preloader = new SentencePreloader(cache, async function* (item) {
    if (item.key === 'old') await gate;
    yield chunk(0.2);
  });
  const old = preloader.start([segment('old')], state => states.push(`old:${state.phase}`));
  await new Promise(resolve => setTimeout(resolve, 0));
  const next = preloader.start([segment('new')], state => states.push(`new:${state.phase}`));
  await next;
  release(); await old;
  assert.equal(cache.get('old'), null);
  assert.ok(cache.get('new'));
  assert.deepEqual(states, ['old:preparing', 'new:preparing', 'new:retained', 'new:stopped']);
});
