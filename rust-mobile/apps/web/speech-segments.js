// Keep the same conservative synthetic-title rule as reader-epub's
// SpeechCursor. A real heading must follow the synthetic title directly, and
// both must match the chapter title; ambiguous or repeated prose is retained.
export function startsWithDuplicateTitle(chapter) {
  const [first, second] = chapter.sentences;
  const title = chapter.title;
  if (!first || !second || !title || !chapter.plainText.startsWith(title)) return false;
  const unclosed = title.trimEnd().replace(/["'”’)\]}」』】]+$/u, '');
  const currentPrefix = /[.!?…。！？]$/u.test(unclosed) ? title : `${title}.`;
  return first.startIndex === 0 && first.blockType == null &&
    (first.text === currentPrefix || first.text === `${title}.`) &&
    second.text === title && second.blockType === 'heading' && second.isBlockStart === true;
}

export function bookSentenceLayout(book, includeTextSizes = false) {
  let total = 0;
  const encoder = includeTextSizes ? new TextEncoder() : null;
  const chapters = book.chapters.map(chapter => {
    const hidden = Number(startsWithDuplicateTitle(chapter));
    const length = chapter.sentences.length - hidden;
    const position = { before: total, hidden, length };
    if (encoder) {
      const offsets = new Float64Array(length + 1);
      for (let index = 0; index < length; index++) {
        offsets[index + 1] = offsets[index] + encoder.encode(chapter.sentences[hidden + index].text).length;
      }
      position.textOffsets = offsets;
    }
    total += length;
    return position;
  });
  let spokenAfter = 0;
  let spokenBytesAfter = 0;
  for (let index = chapters.length - 1; index >= 0; index--) {
    const current = chapters[index];
    current.spokenAfter = spokenAfter;
    if (encoder) current.spokenBytesAfter = spokenBytesAfter;
    if (book.chapters[index].linear !== false) {
      spokenAfter += current.length;
      if (encoder) spokenBytesAfter += current.textOffsets[current.length];
    }
  }
  return { total, chapters };
}

export function bookPercent(layout, chapter, sentence, finished = false) {
  const range = layout.chapters[chapter];
  if (!range || !layout.total) return null;
  const before = range.before + Math.max(0, Math.min(range.length, sentence - range.hidden + Number(finished)));
  return before >= layout.total ? 100 : Math.min(99.9, Math.round(before / layout.total * 1000) / 10);
}

export function bookCompletionLabel(layout, chapter, finished) {
  const range = layout.chapters[chapter];
  if (!finished || !range?.length || range.spokenAfter > 0) return null;
  return range.before + range.length === layout.total
    ? 'Book complete' : 'Narration complete · later chapters available';
}

// What the narrator says for a sentence: its text with note markers and other
// silent ranges blanked out, or nothing for a note, table or listing. Blanks
// keep the length, so word positions still match the visible text.
export function narrated(sentence) {
  const text = sentence.spoken ?? sentence.text;
  return text.trim() ? text : '';
}

// Build one chapter only when the streaming consumer requests it.
export function* narrationSegmentIterator(book, firstChapter, firstSentence) {
  for (let chapterIndex = firstChapter; chapterIndex < book.chapters.length; chapterIndex++) {
    const chapter = book.chapters[chapterIndex];
    if (chapterIndex !== firstChapter && chapter.linear === false) continue;
    let start = chapterIndex === firstChapter ? firstSentence : 0;
    if (start === 0 && startsWithDuplicateTitle(chapter)) start = 1;
    yield { chapter: chapterIndex, start, text: chapter.sentences.slice(start).map(narrated).filter(Boolean).join(' ') };
  }
}

export function narrationSegments(book, firstChapter, firstSentence) {
  return Array.from(narrationSegmentIterator(book, firstChapter, firstSentence),
    ({ start, text }) => ({ start, text }));
}

// Sentence-level playback exposes progress and queue states. Model context and
// prosody may differ from a single chapter request.
export function* narrationSentenceIterator(book, firstChapter, firstSentence) {
  for (let chapterIndex = firstChapter; chapterIndex < book.chapters.length; chapterIndex++) {
    const chapter = book.chapters[chapterIndex];
    if (chapterIndex !== firstChapter && chapter.linear === false) continue;
    let start = chapterIndex === firstChapter ? firstSentence : 0;
    if (start === 0 && startsWithDuplicateTitle(chapter)) start = 1;
    for (let sentenceIndex = start; sentenceIndex < chapter.sentences.length; sentenceIndex++) {
      const text = narrated(chapter.sentences[sentenceIndex]);
      if (text) yield { chapter: chapterIndex, start: sentenceIndex, text };
    }
  }
}
