import { test } from 'node:test';
import assert from 'node:assert/strict';
import { bookCompletionLabel, bookPercent, bookSentenceLayout, narrationSegments, narrationSegmentIterator, narrationSentenceIterator } from './speech-segments.js';

const heading = (title, first = title) => ({
  title, plainText: `${title}\n\nMore.`,
  sentences: [
    { text: first, startIndex: 0, blockType: null },
    { text: title, blockType: 'heading', isBlockStart: true },
    { text: 'More.', blockType: 'paragraph', isBlockStart: true },
  ],
});

test('skips only the synthetic duplicate, preserving chapter and sentence indexes', () => {
  const book = { chapters: [heading('Café!', 'Café!'), heading('A title', 'A title.')] };
  assert.deepEqual(narrationSegments(book, 0, 0), [
    { start: 1, text: 'Café! More.' }, { start: 1, text: 'A title More.' },
  ]);
  assert.deepEqual(narrationSegments(book, 0, 2), [
    { start: 2, text: 'More.' }, { start: 1, text: 'A title More.' },
  ]);
  assert.deepEqual(narrationSegments(book, 1, 0), [{ start: 1, text: 'A title More.' }]);
});

test('accepts legacy extra-period prefix and retains ambiguous repeated prose', () => {
  const legacy = heading('Hello.', 'Hello..');
  assert.equal(narrationSegments({ chapters: [legacy] }, 0, 0)[0].start, 1);
  legacy.sentences[1].blockType = 'paragraph';
  assert.equal(narrationSegments({ chapters: [legacy] }, 0, 0)[0].start, 0);
  legacy.sentences[1].blockType = 'heading';
  legacy.sentences[1].isBlockStart = false;
  assert.equal(narrationSegments({ chapters: [legacy] }, 0, 0)[0].start, 0);
  assert.deepEqual(narrationSegments({ chapters: [{ title: '', plainText: '', sentences: [] }] }, 0, 0), [{ start: 0, text: '' }]);
});

test('future chapter text is not read until the iterator advances', () => {
  let futureReads = 0;
  const future = heading('Later', 'Later.');
  Object.defineProperty(future.sentences[2], 'text', { get() { futureReads++; return 'More.'; } });
  const iterator = narrationSegmentIterator({ chapters: [heading('First', 'First.'), future] }, 0, 0);
  assert.deepEqual(iterator.next().value, { chapter: 0, start: 1, text: 'First More.' });
  assert.equal(futureReads, 0);
  assert.deepEqual(iterator.next().value, { chapter: 1, start: 1, text: 'Later More.' });
  assert.equal(futureReads, 1);
});

test('non-linear chapters remain directly readable but automatic narration skips them', () => {
  const main = heading('Main', 'Main.'), notes = { ...heading('Notes', 'Notes.'), linear: false };
  const next = heading('Next', 'Next.'), appendix = { ...heading('Appendix', 'Appendix.'), linear: false };
  const book = { chapters: [main, notes, next, appendix] };
  assert.deepEqual([...narrationSegmentIterator(book, 0, 0)].map(x => x.chapter), [0, 2]);
  assert.deepEqual([...narrationSegmentIterator(book, 1, 0)].map(x => x.chapter), [1, 2]);
  assert.deepEqual([...narrationSegmentIterator(book, 3, 0)].map(x => x.chapter), [3]);
  assert.deepEqual([...narrationSentenceIterator(book, 0, 0)].map(x => x.chapter), [0, 0, 2, 2]);
  assert.deepEqual([...narrationSentenceIterator(book, 1, 0)].map(x => x.chapter), [1, 1, 2, 2]);
});

test('book progress excludes hidden headings and reserves 100 percent for completion', () => {
  const chapter = heading('First', 'First.');
  const layout = bookSentenceLayout({ chapters: [chapter, { ...chapter, linear: false }] });
  assert.equal(bookPercent(layout, 0, 1), 0);
  assert.equal(bookPercent(layout, 1, 2), 75);
  assert.equal(bookPercent(layout, 1, 2, true), 100);
  const long = bookSentenceLayout({ chapters: [{ ...chapter, sentences: [...chapter.sentences, ...Array(2_000).fill(chapter.sentences[2])] }] });
  assert.equal(bookPercent(long, 0, long.total), 99.9);
  assert.equal(bookPercent(long, 0, long.total, true), 100);
  assert.equal(bookPercent(bookSentenceLayout({ chapters: [] }), 0, 0), null);
});

test('completion distinguishes unread supplementary material from the book end', () => {
  const chapter = heading('First', 'First.');
  const layout = bookSentenceLayout({ chapters: [chapter, chapter, { ...chapter, linear: false }] });
  assert.equal(bookCompletionLabel(layout, 0, true), null);
  assert.equal(bookCompletionLabel(layout, 1, false), null);
  assert.equal(bookCompletionLabel(layout, 1, true), 'Narration complete · later chapters available');
  assert.equal(bookCompletionLabel(layout, 2, true), 'Book complete');
  assert.equal(bookCompletionLabel(layout, 3, true), null);
});

test('silent text is shown but not narrated, and keeps word positions', () => {
  const book = { chapters: [{ title: 'One', plainText: 'x', sentences: [
    { text: 'The word¹ ends.', spoken: 'The word   ends.', startIndex: 0 },
    { text: '¹ A note.', spoken: '' },
    { text: 'More.' },
  ] }] };
  assert.deepEqual([...narrationSentenceIterator(book, 0, 0)].map(({ start, text }) => [start, text]),
    [[0, 'The word   ends.'], [2, 'More.']]);
  assert.equal(narrationSegments(book, 0, 0)[0].text, 'The word   ends. More.');
});
