import test from 'node:test';
import assert from 'node:assert/strict';
import { planLeokaniChunks } from './leokani-chunks.js';

const vocab = Object.fromEntries([...new Set('abcdefghijklmnopqrstuvwxyz ,.!?')].map((c, i) => [c, i + 1]));

test('long phonemes split at whitespace without dropping or reordering bytes', () => {
  const text = 'aa bb cc dd';
  const words = [{ source: [0, 2], phonemes: [0, 2] }, { source: [3, 5], phonemes: [3, 5] },
    { source: [6, 8], phonemes: [6, 8] }, { source: [9, 11], phonemes: [9, 11] }];
  const result = planLeokaniChunks(text, text, vocab, words, true, 5);
  assert.equal(result.mapped, true);
  assert.deepEqual(result.chunks.map(c => text.slice(c.start, c.end)), ['aa ', 'bb ', 'cc dd']);
  assert.equal(result.chunks.map(c => text.slice(c.start, c.end)).join(''), text);
});

test('incomplete provenance preserves audio but disables all chunk timing', () => {
  const result = planLeokaniChunks('aa bb cc', 'aa bb cc', vocab, [{ source: [0, 2], phonemes: [0, 2] }], false, 5);
  assert.equal(result.mapped, false);
  assert.equal(result.chunks.map(c => 'aa bb cc'.slice(c.start, c.end)).join(''), 'aa bb cc');
  assert.equal(planLeokaniChunks('aa bb cc', 'aa bb cc', vocab, [{ source: [0, 2], phonemes: [0, 2] }], true, 5).mapped, false);
});

test('mapped multiword expansions cannot be divided between chunks', () => {
  const mapping = [{ source: [0, 1], phonemes: [0, 2] }, { source: [0, 1], phonemes: [3, 5] }, { source: [2, 3], phonemes: [6, 8] }];
  assert.throws(() => planLeokaniChunks('2 z', 'aa bb cc', vocab, mapping, true, 4), /safe word boundary/);
});

test('adaptive retry protects an already validated source group within its slice', () => {
  const protectedWords = [{ source: [0, 1], phonemes: [0, 2] }, { source: [0, 1], phonemes: [3, 5] }];
  // Without protection this cut would split the two spoken words mapped to
  // the same source word. It must fail rather than split that source group.
  assert.throws(() => planLeokaniChunks('2', 'aa bb', vocab, null, false, 3, protectedWords), /safe word boundary/);
});

test('rejects unsupported and unsplittable input', () => {
  assert.throws(() => planLeokaniChunks('a', 'aa€', vocab, null, false, 2), /cannot pronounce/);
  assert.throws(() => planLeokaniChunks('aaaa', 'aaaa', vocab, null, false, 3), /safe word boundary/);
});

test('stream planning can retain the full sentence beyond sixteen chunks', () => {
  const text = 'a '.repeat(40);
  const { chunks } = planLeokaniChunks(text, text, vocab, null, false, 4);
  assert.equal(chunks.length, 20);
  assert.ok(chunks.every(chunk => chunk.endByte - chunk.startByte === 4));
  assert.equal(chunks.map(chunk => text.slice(chunk.start, chunk.end)).join(''), text);
});

test('grapheme and byte positions remain intact for unicode phonemes', () => {
  const text = 'é é é', ipa = 't͡s t͡s t͡s';
  const unicodeVocab = { 't͡': 1, s: 2, ' ': 3 };
  const chunks = planLeokaniChunks(text, ipa, unicodeVocab, null, false, 3).chunks;
  assert.equal(chunks.map(c => ipa.slice(c.start, c.end)).join(''), ipa);
  assert.deepEqual(chunks.map(c => c.startByte), [0, 5, 10]);
});
