import { test } from 'node:test';
import assert from 'node:assert/strict';
import { chapterPercent, chapterStateAt, recordPreparedSentence, summarizeChapterTrack } from './timeline.js';

const chapterGradient = (...args) => summarizeChapterTrack(...args).gradient;

test('progress cannot round up to completion while a sentence remains', () => {
  assert.equal(chapterPercent(0, 0), 0);
  assert.equal(chapterPercent(1, 13), 8);
  assert.equal(chapterPercent(360, 361), 99);
  assert.equal(chapterPercent(361, 361), 100);
});

test('unavailable sentences paint and announce failure until preparation or retention takes precedence', () => {
  const queued = new Set(), failed = new Set([1, 2, 3]), retained = new Set([2]);
  assert.equal(chapterStateAt(1, 1, queued, null, retained, [], queued, [], failed), 'Could not prepare');
  assert.equal(chapterStateAt(1, 1, queued, 1, retained, [], queued, [], failed), 'Preparing');
  assert.equal(chapterStateAt(2, 1, queued, null, retained, [], queued, [], failed), 'Retained');
  assert.equal(chapterStateAt(1, 4, queued, null, retained, [], queued, [], failed), 'Passed');
  assert.match(chapterGradient(5, 1, queued, null, retained, [], queued, [], failed), /var\(--timeline-unavailable\) 20% 40%/);
});

test('timeline preserves exact state order and coalesces adjacent sentences', () => {
  assert.equal(chapterGradient(6, 1, new Set([1, 2, 3]), 4),
    'linear-gradient(to right, var(--timeline-passed) 0% 16.666666666666664%, var(--timeline-current) 16.666666666666664% 33.33333333333333%, var(--timeline-queued) 33.33333333333333% 66.66666666666666%, var(--timeline-preparing) 66.66666666666666% 83.33333333333334%, var(--timeline-pending) 83.33333333333334% 100%)');
  assert.equal(chapterGradient(0, 0, new Set(), null), 'none');
  assert.equal((chapterGradient(10000, 0, new Set(), null).match(/var\(--timeline-[a-z-]+\)/g) ?? []).length, 2);
});

test('sparse gradient matches the per-sentence reference across state combinations', () => {
  function reference(total, current, queued, preparing) {
    const color = index => index < current ? 'var(--timeline-passed)' : index === current ? 'var(--timeline-current)' :
      index === preparing ? 'var(--timeline-preparing)' : queued.has(index) ? 'var(--timeline-queued)' : 'var(--timeline-pending)';
    const stops = [];
    let start = 0, previous = color(0);
    for (let i = 1; i <= total; i++) {
      const next = i < total ? color(i) : null;
      if (next !== previous) {
        stops.push(`${previous} ${start / total * 100}% ${i / total * 100}%`);
        start = i; previous = next;
      }
    }
    return `linear-gradient(to right, ${stops.join(', ')})`;
  }
  let seed = 0x126843;
  const random = max => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed % max; };
  for (let run = 0; run < 2000; run++) {
    const total = random(80) + 1, current = random(total + 4) - 2;
    const queued = new Set(Array.from({ length: random(25) }, () => random(total + 4) - 2));
    const preparing = random(4) ? random(total + 4) - 2 : null;
    assert.equal(chapterGradient(total, current, queued, preparing), reference(total, current, queued, preparing));
  }
  assert.match(chapterGradient(1_000_000_000, 5, new Set([8, 9]), 10), /var\(--timeline-preparing\)/);
});

test('waiting ranges, preparation and retained audio stay distinct', () => {
  assert.equal(chapterGradient(6, 0, new Set(), 2, new Set([1]), [[2, 4], [5, 6]]),
    'linear-gradient(to right, var(--timeline-current) 0% 16.666666666666664%, var(--timeline-retained) 16.666666666666664% 33.33333333333333%, var(--timeline-preparing) 33.33333333333333% 50%, var(--timeline-waiting) 50% 66.66666666666666%, var(--timeline-pending) 66.66666666666666% 83.33333333333334%, var(--timeline-waiting) 83.33333333333334% 100%)');
});

test('retained alignment has the same color as queued alignment and preserves the current position', () => {
  const gradient = chapterGradient(5, 1, new Set([1, 2, 3]), null, new Set(), [], new Set([1, 2, 4]));
  assert.equal(gradient,
    'linear-gradient(to right, var(--timeline-passed) 0% 20%, var(--timeline-current) 20% 40%, var(--timeline-aligned) 40% 60%, var(--timeline-queued) 60% 80%, var(--timeline-aligned) 80% 100%)');
});

test('seek preview uses the same priority as the painted track', () => {
  const state = index => chapterStateAt(index, 1, new Set([1, 2, 3]), 4,
    new Set([3]), [[4, 6]], new Set([2, 3, 6]));
  assert.deepEqual(Array.from({ length: 7 }, (_, index) => state(index)),
    ['Passed', 'Current', 'Aligned', 'Aligned', 'Preparing', 'Waiting', 'Aligned']);
});

test('the current preparation stage takes precedence over retained or queued audio', () => {
  const queued = new Set([2]);
  const retained = new Set([2, 3]);
  assert.equal(chapterStateAt(2, 0, queued, 2, retained), 'Preparing');
  assert.match(chapterGradient(4, 0, queued, 2), /var\(--timeline-preparing\)/);
  assert.equal(queued.size, 1);
  assert.equal(chapterStateAt(2, 0, queued, null, retained), 'Queued');
  assert.equal(chapterStateAt(3, 0, queued, null, retained), 'Retained');
});

test('a submitted prefix keeps its state until the output is fully queued', () => {
  const empty = new Set();
  const partial = new Set([2]);
  const state = (queued, retained, preparing) =>
    chapterStateAt(2, 0, queued, preparing, retained, [], empty, [], null, null, partial);
  assert.equal(state(empty, empty, 2), 'Partly sent');
  assert.equal(state(partial, empty, null), 'Queued');
  assert.equal(state(empty, partial, null), 'Partly sent');
  assert.match(chapterGradient(4, 0, empty, null, empty, [], empty, [], null, null, partial), /var\(--timeline-partly-sent\) 50% 75%/);
});

test('preparation history merges across seeks and follows playable and waiting states', () => {
  const prepared = [];
  for (const index of [1, 3, 2, 4, 3, 7, 8, 9, 6]) recordPreparedSentence(prepared, index);
  assert.deepEqual(prepared, [[1, 5], [6, 10]]);
  const state = index => chapterStateAt(index, 1, new Set([2]), 5, new Set([4]), [[6, 7]], new Set([7]), prepared);
  assert.deepEqual(Array.from({ length: 11 }, (_, index) => state(index)),
    ['Passed', 'Current', 'Queued', 'Prepared earlier', 'Retained', 'Preparing', 'Waiting', 'Aligned', 'Prepared earlier', 'Prepared earlier', 'Not prepared']);
  const { gradient, preparedEarlier } = summarizeChapterTrack(11, 1, new Set([2]), 5,
    new Set([4]), [[6, 7]], new Set([7]), prepared);
  assert.match(gradient, /var\(--timeline-prepared-earlier\)/);
  assert.equal(preparedEarlier, 3);
  const saved = new Set([0, 2, 3, 6]);
  const withSaved = index => chapterStateAt(index, 1, new Set([2]), 5, new Set([4]), [[6, 7]], new Set([7]),
    prepared, null, null, null, saved);
  assert.deepEqual([0, 2, 3, 6, 8].map(withSaved), ['Passed', 'Queued', 'Saved audio', 'Saved audio', 'Prepared earlier']);
  assert.equal(summarizeChapterTrack(11, 1, new Set([2]), 5, new Set([4]), [[6, 7]], new Set([7]),
    prepared, null, null, null, saved).preparedEarlier, 2);
  assert.equal(summarizeChapterTrack(1_000_000_000, 2, new Set(), null, new Set(), [], new Set(),
    [[0, 1_000_000_000]]).preparedEarlier, 999_999_997);
});

test('sparse waiting ranges match a per-sentence reference', () => {
  let seed = 0x72a44;
  const random = max => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed % max; };
  for (let run = 0; run < 500; run++) {
    const total = 2 + random(70), current = random(total);
    const queued = new Set(), retained = new Set(), waiting = [];
    let start = null;
    for (let i = 0; i <= total; i++) {
      const pending = i < total && random(3) === 0;
      if (pending && start === null) start = i;
      if (!pending && start !== null) { waiting.push([start, i]); start = null; }
      if (i < total && random(8) === 0) queued.add(i);
      if (i < total && random(8) === 0) retained.add(i);
    }
    const preparing = random(total);
    const color = index => index < current ? 'var(--timeline-passed)' : index === current ? 'var(--timeline-current)' :
      index === preparing ? 'var(--timeline-preparing)' : queued.has(index) ? 'var(--timeline-queued)' : retained.has(index) ? 'var(--timeline-retained)' :
        waiting.some(([from, to]) => from <= index && index < to) ? 'var(--timeline-waiting)' : 'var(--timeline-pending)';
    const stops = [];
    let from = 0, previous = color(0);
    for (let i = 1; i <= total; i++) {
      const next = i < total ? color(i) : null;
      if (next !== previous) { stops.push(`${previous} ${from / total * 100}% ${i / total * 100}%`); from = i; previous = next; }
    }
    assert.equal(chapterGradient(total, current, queued, preparing, retained, waiting), `linear-gradient(to right, ${stops.join(', ')})`);
  }
});
