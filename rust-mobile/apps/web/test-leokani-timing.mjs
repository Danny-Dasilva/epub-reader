import test from 'node:test';
import assert from 'node:assert/strict';
import { leokaniWordTimings } from './leokani-timing.js';

const provenance = [
  { source: [0, 2], phonemes: [0, 2] },
  { source: [3, 5], phonemes: [3, 5] },
];
const duration = BigInt64Array.from([1n, 2n, 3n, 1n, 4n, 5n, 0n]);

test('maps model token durations to source UTF-8 byte ranges', () => {
  assert.deepEqual(leokaniWordTimings('hi yo', 'ab cd', provenance, true, duration, 16), {
    ranges: [
      { sourceStart: 0, sourceEnd: 2, startFrame: 300, endFrame: 1800 },
      { sourceStart: 3, sourceEnd: 5, startFrame: 2100, endFrame: 4800 },
    ], warning: null,
  });
});

test('partial provenance warns; zero duration suppresses the whole source group', () => {
  const result = leokaniWordTimings('hi yo', 'ab cd', provenance, false,
    BigInt64Array.from([1n, 2n, 0n, 1n, 4n, 5n, 0n]), 13);
  assert.deepEqual(result.ranges, [{ sourceStart: 3, sourceEnd: 5, startFrame: 1200, endFrame: 3900 }]);
  assert.match(result.warning, /some words/i);
});

test('multiple pronunciations of one displayed number form a single interval', () => {
  const mappings = [{ source: [0, 1], phonemes: [0, 2] }, { source: [0, 1], phonemes: [3, 5] }];
  assert.deepEqual(leokaniWordTimings('2', 'ab cd', mappings, true, duration, 16).ranges,
    [{ sourceStart: 0, sourceEnd: 1, startFrame: 300, endFrame: 4800 }]);
});

test('rejects malformed durations, ordering, unicode splits and token splits', () => {
  const reject = (text, phonemes, map, d, frames) => assert.equal(leokaniWordTimings(text, phonemes, map, true, d, frames).ranges, null);
  reject('hi yo', 'ab cd', provenance, duration, 15);
  reject('hi yo', 'ab cd', provenance, BigInt64Array.from([1n, 2n, -1n, 1n, 4n, 5n, 0n]), 12);
  reject('e\u0301', 'ab', [{ source: [0, 1], phonemes: [0, 2] }], BigInt64Array.from([0n, 1n, 1n, 0n]), 2);
  reject('hi yo', 'ab cd', [...provenance].reverse(), duration, 16);
  reject('hi', 't\u0361s', [{ source: [0, 2], phonemes: [0, 1] }], BigInt64Array.from([0n, 1n, 1n, 0n]), 2);
});
