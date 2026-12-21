import test from 'node:test';
import assert from 'node:assert/strict';
import { chapterMinimumTotal, estimateRemaining, estimateChapterDetails, formatClock, formatDuration, formatRemainingDuration, remainingMinimum, rememberDuration } from './chapter-estimate.js';
import { bookSentenceLayout } from './speech-segments.js';

function estimateAmounts(...args) {
  const { chapter, narration, scope } = estimateRemaining(...args);
  return { chapter, narration, scope };
}

test('rough chapter clock and pace use completed sentence estimates and playback rate', () => {
  const chapter = { length: 4 };
  assert.deepEqual(estimateChapterDetails(chapter, 2, [], 1), { elapsed: 10, total: 20, sentencesPerMinute: 12 });
  assert.deepEqual(estimateChapterDetails(chapter, 2, [2, 4], 1.5), { elapsed: 4, total: 8, sentencesPerMinute: 30 });
  assert.deepEqual(estimateChapterDetails(chapter, 2, [2, 4], 1.5, 1), { elapsed: 5, total: 8, sentencesPerMinute: 30 });
  assert.equal(estimateChapterDetails(chapter, 2, [2, 4], 1.5, 20).elapsed, 6);
  assert.equal(estimateChapterDetails(chapter, 4, [2, 4], 1.5, 1).elapsed, 8);
  assert.equal(estimateChapterDetails(chapter, 8, [2], 1).elapsed, 8);
  assert.equal(estimateChapterDetails(chapter, 0, [2], 0), null);
  assert.equal(formatClock(65.9), '1:05');
  assert.equal(formatClock(3661), '1:01:01');
});

test('a partial chapter total keeps time already presented across both rate changes', () => {
  const known = new Map([[0, { seconds: 90 }], [1, { seconds: 40, minimum: true }], [2, { seconds: 20 }]]);
  assert.equal(chapterMinimumTotal(known, 1, 2, 2.5, 190), 217);
  assert.equal(chapterMinimumTotal(known, 1, 0.5, 10, 47.5), 157);
  assert.equal(chapterMinimumTotal(known, 1, 2, 2.5, 190.6), 218);
  assert.equal(chapterMinimumTotal(known, 2, 2, 0, 190), null);
});

test('partial audio supplies only a minimum and a seek past it uses the ordinary estimate', () => {
  const chapter = { sentences: [1, 2, 3, 4] };
  const layout = bookSentenceLayout({ chapters: [chapter] });
  const known = new Map([[2, { seconds: 87.4, minimum: true }]]);
  assert.equal(remainingMinimum(known, 2, 1), 87);
  assert.equal(remainingMinimum(known, 2, 2, 2), 41);
  assert.equal(remainingMinimum(known, 1, 2, 10), 43);
  assert.equal(remainingMinimum(known, 3, 1), null);
  assert.equal(remainingMinimum(known, 2, 1, 90), 0);
  assert.equal(formatRemainingDuration(120, 87), 'at least 1m 27s');
  assert.equal(formatRemainingDuration(5, 0), 'unknown');
  assert.equal(estimateRemaining(layout, 0, 3, [3], known).chapter, 3);
  known.set(2, { seconds: 100, minimum: false });
  assert.equal(remainingMinimum(known, 2, 1), null);
  assert.equal(estimateRemaining(layout, 0, 2, [3], known).chapter, 103);
  assert.equal(estimateChapterDetails(layout.chapters[0], 2, [3], 2, 5, known).elapsed, 8);
});

test('estimates narration from completed generated durations and skips later supplementary chapters', () => {
  const chapters = [{ sentences: [1, 2, 3] }, { linear: false, sentences: [1, 2] }, { sentences: [1, 2] }];
  const layout = bookSentenceLayout({ chapters });
  const samples = [];
  assert.deepEqual(estimateAmounts(layout, 0, 1, samples), { chapter: 10, narration: 20, scope: 'Narration left' });
  rememberDuration(samples, 2);
  rememberDuration(samples, 4);
  rememberDuration(samples, NaN);
  rememberDuration(samples, 0);
  assert.deepEqual(estimateAmounts(layout, 0, 1, samples), { chapter: 6, narration: 12, scope: 'Narration left' });
  assert.deepEqual(estimateAmounts(layout, 0, 3, samples), { chapter: 0, narration: 6, scope: 'Narration left' });
  assert.deepEqual(estimateAmounts(layout, 1, 1, samples), { chapter: 3, narration: 9, scope: 'Book left' });
  assert.deepEqual(estimateAmounts(layout, 2, 99, samples), { chapter: 0, narration: 0, scope: 'Book left' });
  assert.equal(estimateRemaining(layout, 4, 0, samples), null);
  for (let i = 0; i < 40; i++) rememberDuration(samples, 1);
  assert.equal(samples.length, 32);
  assert.equal(formatDuration(65), '1m 5s');
  assert.equal(formatDuration(3600), '1h 0m');
});

test('estimates visible narration without a duplicated synthetic heading', () => {
  const chapter = { title: 'First', plainText: 'First\n\nMore.', sentences: [
    { text: 'First.', startIndex: 0, blockType: null },
    { text: 'First', blockType: 'heading', isBlockStart: true },
    { text: 'More.' },
  ] };
  const layout = bookSentenceLayout({ chapters: [chapter, chapter, { linear: false, sentences: [] }] });
  assert.deepEqual(estimateAmounts(layout, 0, 0, []), { chapter: 10, narration: 20, scope: 'Book left' });
  assert.deepEqual(estimateAmounts(layout, 0, 1, [2]), { chapter: 2, narration: 6, scope: 'Book left' });
});

test('measured later audio replaces only the estimate for those sentences', () => {
  const layout = bookSentenceLayout({ chapters: [
    { sentences: [1, 2] },
    { linear: false, sentences: [1, 2] },
    { sentences: [1, 2, 3] },
  ] });
  const known = new Map([[1, { seconds: 4 }]]);
  const later = { count: 2, seconds: 21, hasMinimum: true };
  assert.deepEqual(estimateAmounts(layout, 0, 1, [2], known, later),
    { chapter: 4, narration: 27, scope: 'Narration left' });
  assert.deepEqual(estimateAmounts(layout, 0, 2, [2], known, later),
    { chapter: 0, narration: 23, scope: 'Narration left' });
  assert.equal(remainingMinimum(known, 1, 2, 1), null);
  assert.equal(remainingMinimum(known, 1, 2, 1, later), 11);
  assert.equal(remainingMinimum(known, 2, 2, 1, later), 10);
});

test('keeps complete PCM durations fractional until formatting at the playback rate', () => {
  const chapter = { sentences: [1, 2, 3] };
  const layout = bookSentenceLayout({ chapters: [chapter] });
  const known = new Map([[0, { seconds: 18.0625 }], [1, { seconds: 7.5 }], [2, { seconds: 7.5 }]]);
  const remaining = estimateRemaining(layout, 0, 1, [], known);
  assert.equal(remaining.chapter, 15);
  assert.equal(formatDuration(estimateRemaining(layout, 0, 2, [], known).chapter / 0.5), '15s');
  assert.equal(estimateChapterDetails(layout.chapters[0], 1, [], 0.5, 0, known).elapsed, 36.125);
  known.delete(0);
  assert.equal(estimateChapterDetails(layout.chapters[0], 1, [], 0.5, 0, known).elapsed, 10);
});

test('uses UTF-8 text length for unknown speech and replaces it with measured audio', () => {
  const chapter = { sentences: [{ text: 'Go.' }, { text: 'é'.repeat(100) }] };
  const supplementary = { linear: false, sentences: [{ text: 'z'.repeat(900) }] };
  const laterChapter = { sentences: [{ text: 'x'.repeat(20) }] };
  const layout = bookSentenceLayout({ chapters: [chapter, supplementary, laterChapter] }, true);
  const cold = estimateRemaining(layout, 0, 0, []);
  const known = new Map([[0, { seconds: 1 }]]);
  const prepared = estimateRemaining(layout, 0, 0, [1], known);
  assert.equal(formatDuration(cold.narration / 2), '8s');
  assert.equal(formatDuration(prepared.narration / 2), '8s');
  assert.equal(prepared.roughNarration, true);
  assert.equal(estimateRemaining(layout, 0, 1, [1], known).chapter, 11.85);
  known.set(1, { seconds: 16 });
  const measured = estimateRemaining(layout, 0, 0, [1], known, { count: 1, seconds: 4, bytes: 20 });
  assert.deepEqual(measured, { chapter: 17, narration: 21, scope: 'Narration left', roughChapter: false, roughNarration: false });
});
