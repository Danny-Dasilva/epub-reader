import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SentenceAudioCache, SentenceCapture } from './sentence-audio-cache.js';

test('retains only complete finite PCM inside a fixed byte budget', () => {
  const cache = new SentenceAudioCache(20);
  const good = [{ pcm: new Float32Array([0.1, -0.1]), timing: null }];
  assert.equal(cache.put('a', good, cache.epoch), true);
  assert.equal(cache.bytes, 8);
  assert.notEqual(cache.get('a').chunks[0].pcm, good[0].pcm);
  const expected = cache.get('a').chunks[0].pcm[0];
  good[0].pcm[0] = 0.9;
  assert.equal(cache.get('a').chunks[0].pcm[0], expected);
  assert.equal(cache.put('bad', [{ pcm: new Float32Array([NaN]) }], cache.epoch), false);
  assert.equal(cache.put('empty', [], cache.epoch), false);
  assert.equal(cache.put('large', [{ pcm: new Float32Array(4) }], cache.epoch), false);
  assert.equal(cache.get('a').chunks[0].pcm[0], expected);
  assert.equal(cache.bytes, 8);
  assert.equal(cache.put('a', [{ pcm: new Float32Array(3) }], cache.epoch), true);
  assert.equal(cache.bytes, 12);
});

test('clearing fences late generations and resets the byte budget', () => {
  const cache = new SentenceAudioCache(16), oldEpoch = cache.epoch;
  const chunks = [{ pcm: new Float32Array([1]) }];
  assert.equal(cache.put('old', chunks, oldEpoch), true);
  cache.clear();
  assert.equal(cache.put('old', chunks, oldEpoch), false);
  assert.equal(cache.get('old'), null);
  assert.equal(cache.put('new', chunks, cache.epoch), true);
  assert.equal(cache.bytes, 4);
});

test('disk results must be finite and belong to the current cache epoch and playback', async () => {
  const cache = new SentenceAudioCache(512);
  const chunks = [{ pcm: new Float32Array([0.1]), timing: {
    ranges: [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 1 }],
  } }];
  const controller = new AbortController();
  const observed = [];
  const observe = (key, frames) => observed.push([key, frames]);
  assert.equal(await cache.restore('bad', async () => [{ pcm: new Float32Array([Infinity]) }], controller.signal, null, observe), null);
  assert.equal(await cache.restore('good', async () => chunks, controller.signal, null, observe), 'retained');
  assert.deepEqual(cache.get('good').chunks, chunks);
  assert.equal(cache.get('good').frames, 1);
  const diskOnly = new SentenceAudioCache(512, 1);
  assert.ok(diskOnly.put('other', chunks, diskOnly.epoch));
  assert.equal(await diskOnly.restore('disk-only', async () => chunks, controller.signal, null, observe), 'full');
  assert.deepEqual(observed, [['good', 1], ['disk-only', 1]]);
  const reset = cache.restore('other-book', async () => { cache.clear(); return chunks; }, controller.signal);
  assert.equal(await reset, null);
  const cancelled = cache.restore('cancelled', async () => { controller.abort(); return chunks; }, controller.signal);
  assert.equal(await cancelled, null);
  assert.equal(cache.bytes, 0);
});

test('retains alignment with the exact cached samples and inside the same budget', () => {
  const cache = new SentenceAudioCache(512);
  const chunks = [{ pcm: new Float32Array([0.1, 0.2]) }];
  const ranges = [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 2 }];
  assert.equal(cache.put('one', chunks, cache.epoch), true);
  const entry = cache.get('one');
  const pcm = entry.chunks[0].pcm;
  assert.equal(cache.retainAsr('one', entry, ranges), true);
  assert.equal(cache.get('one').chunks[0].pcm, pcm);
  assert.deepEqual(cache.get('one').asr, ranges);
  assert.notEqual(cache.get('one').asr[0], ranges[0]);
  assert.ok(cache.bytes > pcm.byteLength);
  assert.equal(cache.put('one', chunks, cache.epoch), true);
  assert.equal(cache.retainAsr('one', entry, ranges), false);
  assert.equal(cache.bytes, pcm.byteLength);
  const tight = new SentenceAudioCache(pcm.byteLength);
  assert.equal(tight.put('one', chunks, tight.epoch), true);
  assert.equal(tight.retainAsr('one', tight.get('one'), ranges), false);
  assert.ok(tight.get('one').chunks[0].pcm);
});

test('restores valid acoustic timings and still admits PCM with invalid timing metadata', async () => {
  const cache = new SentenceAudioCache(1024);
  const signal = new AbortController().signal;
  const chunks = [{ pcm: new Float32Array([0.1, 0.2]) }];
  const ranges = [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 2 }];
  const observed = [];
  const observe = (...entry) => observed.push(entry);
  assert.equal(await cache.restore('valid', async () => ({ chunks, asr: ranges }), signal, null, observe), 'retained');
  assert.deepEqual(cache.get('valid').asr, ranges);
  assert.ok(cache.get('valid').bytes > chunks[0].pcm.byteLength);
  const invalid = [{ ...ranges[0], endFrame: 3 }];
  assert.equal(await cache.restore('invalid', async () => ({ chunks, asr: invalid }), signal, null, observe), 'retained');
  assert.equal(cache.get('invalid').asr, undefined);
  assert.deepEqual(cache.get('invalid').chunks[0].pcm, chunks[0].pcm);
  assert.deepEqual(observed, [['valid', 2, true], ['invalid', 2, false]]);
});

test('limits tiny entries and refuses unbounded keys or chunk counts', () => {
  const cache = new SentenceAudioCache(1024, 1), part = { pcm: new Float32Array([1]) };
  assert.equal(cache.put('a', [part], cache.epoch), true);
  assert.equal(cache.put('b', [part], cache.epoch), false);
  assert.equal(cache.put('a', Array(1025).fill(part), cache.epoch), false);
  assert.equal(cache.put('x'.repeat(16_385), [part], cache.epoch), false);
  assert.equal(cache.put('a', [{ ...part, timing: { warning: 'x'.repeat(262_145) } }], cache.epoch), false);
});

test('rotates unprotected audio and leaves the cache intact when a sentence cannot fit', () => {
  const cache = new SentenceAudioCache(20, 3);
  const sentence = [{ pcm: new Float32Array(2) }];
  const protectedKeys = new Set(['current', 'next']);
  for (const key of ['current', 'next']) assert.ok(cache.put(key, sentence, cache.epoch, protectedKeys));
  const short = [{ pcm: new Float32Array(1) }];
  assert.ok(cache.put('old tail', short, cache.epoch, protectedKeys));
  const previous = cache.get('old tail');
  assert.equal(cache.put('too large', sentence, cache.epoch, protectedKeys), false);
  assert.equal(cache.get('old tail'), previous);
  assert.ok(cache.put('new tail', short, cache.epoch, protectedKeys));
  assert.equal(cache.get('old tail'), null);
  assert.ok(cache.get('current') && cache.get('next') && cache.get('new tail'));
  assert.equal(cache.bytes, 20);
});

test('playback capture retains complete chunks only within the remaining budget and epoch', () => {
  const cache = new SentenceAudioCache(16);
  const capture = new SentenceCapture(cache, 'first');
  capture.add(new Float32Array([0.1, 0.2]));
  assert.equal(cache.get('first'), null);
  assert.equal(capture.finish(), true);
  assert.equal(cache.bytes, 8);
  const large = new SentenceCapture(cache, 'second');
  large.add(new Float32Array(3));
  assert.equal(large.finish(), false);
  assert.equal(cache.get('second'), null);
  const stale = new SentenceCapture(cache, 'stale');
  stale.add(new Float32Array([0.1]));
  cache.clear();
  assert.equal(stale.finish(), false);
  assert.equal(cache.get('stale'), null);
});
