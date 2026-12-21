// A word range is supplied in original UTF-8 bytes by the Rust mapper.
export function isVisibleSegment(segment, chapter, sentence) {
  return !!segment && segment.chapter === chapter && segment.start === sentence;
}

// Word callbacks commonly revisit the same sentence many times. Cache only
// one bounded sentence, and only codepoint/grapheme boundaries, so repeated
// highlights do not re-segment the whole sentence. Larger text uses the
// original streaming conversion below instead of retaining an unbounded map.
const MAX_CACHED_UTF8_BYTES = 65_536;
let cachedBoundaries;

function boundariesFor(text, Segmenter) {
  if (cachedBoundaries?.text === text && cachedBoundaries.Segmenter === Segmenter) return cachedBoundaries;
  cachedBoundaries = undefined;
  // UTF-8 cannot be shorter than the number of UTF-16 code units here.
  if (text.length > MAX_CACHED_UTF8_BYTES) return null;
  const bytes = new TextEncoder().encode(text);
  // Pass this temporary buffer to the fallback rather than encoding the same
  // oversized non-ASCII sentence a second time. It is not retained.
  if (bytes.length > MAX_CACHED_UTF8_BYTES) return { uncachedBytes: bytes };
  const offsets = new Int32Array(bytes.length + 1).fill(-1);
  let byteOffset = 0, utf16Offset = 0;
  offsets[0] = 0;
  for (const character of text) {
    const code = character.codePointAt(0);
    // TextEncoder replaces an unpaired UTF-16 surrogate with U+FFFD.
    byteOffset += code <= 0x7f ? 1 : code <= 0x7ff ? 2 : code <= 0xffff ? 3 : 4;
    utf16Offset += character.length;
    offsets[byteOffset] = utf16Offset;
  }
  const graphemes = new Uint8Array(text.length + 1);
  if (Segmenter) {
    for (const item of new Segmenter(undefined, { granularity: 'grapheme' }).segment(text)) graphemes[item.index] = 1;
    graphemes[text.length] = 1;
  } else if (/^[\x00-\x7f]*$/.test(text)) {
    graphemes.fill(1);
    for (let i = 1; i < text.length; i++) if (text[i - 1] === '\r' && text[i] === '\n') graphemes[i] = 0;
  }
  return cachedBoundaries = { text, Segmenter, offsets, graphemes };
}

export function utf8RangeToUtf16(text, start, end) {
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || start >= end) return null;
  let uncachedBytes;
  try {
    const Segmenter = typeof Intl.Segmenter === 'function' ? Intl.Segmenter : null;
    const cached = boundariesFor(text, Segmenter);
    if (cached?.uncachedBytes) {
      uncachedBytes = cached.uncachedBytes;
    } else if (cached) {
      if (end >= cached.offsets.length) return null;
      const begin = cached.offsets[start], finish = cached.offsets[end];
      return begin >= 0 && finish >= 0 && cached.graphemes[begin] && cached.graphemes[finish]
        ? [begin, finish] : null;
    }
  } catch { return null; }
  const bytes = uncachedBytes ?? new TextEncoder().encode(text);
  if (end > bytes.length) return null;
  const decoder = new TextDecoder('utf-8', { fatal: true });
  try {
    const prefix = decoder.decode(bytes.subarray(0, start));
    const word = decoder.decode(bytes.subarray(start, end));
    // Decode the suffix too, ensuring both boundaries are full UTF-8 codepoints.
    decoder.decode(bytes.subarray(end));
    const begin = prefix.length, finish = begin + word.length;
    if (typeof Intl.Segmenter === 'function') {
      const boundaries = new Set([text.length]);
      for (const item of new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(text)) boundaries.add(item.index);
      if (!boundaries.has(begin) || !boundaries.has(finish)) return null;
    } else {
      // CRLF is the only multi-codepoint ASCII extended grapheme. Without a
      // segmenter, reject Unicode and boundaries inside CRLF rather than
      // painting part of a visible character or line-break sequence.
      if (!/^[\x00-\x7f]*$/.test(text)) return null;
      const splitsCrLf = offset => offset > 0 && text[offset - 1] === '\r' && text[offset] === '\n';
      if (splitsCrLf(begin) || splitsCrLf(finish)) return null;
    }
    return [begin, finish];
  } catch { return null; }
}

// Paint the active word and its spoken prefix without splitting formatted text.
export function setSpokenWord(root, text, range) {
  if (!root && !range) cachedBoundaries = undefined;
  if (!globalThis.CSS?.highlights || typeof globalThis.Highlight !== 'function') return false;
  CSS.highlights.delete('narrator-spoken-word');
  CSS.highlights.delete('narrator-spoken-prefix');
  if (!range) return true;
  const offsets = utf8RangeToUtf16(text, range.sourceStart, range.sourceEnd);
  if (!root || root.textContent !== text || !offsets) return false;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  let node, total = 0, first, begin, end;
  while ((node = walker.nextNode())) {
    const next = total + node.data.length;
    if (!first && next > total) first = node;
    if (!begin && offsets[0] >= total && offsets[0] < next) begin = [node, offsets[0] - total];
    if (offsets[1] > total && offsets[1] <= next) { end = [node, offsets[1] - total]; break; }
    total = next;
  }
  if (!begin || !end) return false;
  const domRange = document.createRange();
  domRange.setStart(...begin);
  domRange.setEnd(...end);
  if (offsets[0] > 0) {
    const prefix = document.createRange();
    prefix.setStart(first, 0);
    prefix.setEnd(...begin);
    CSS.highlights.set('narrator-spoken-prefix', new Highlight(prefix));
  }
  CSS.highlights.set('narrator-spoken-word', new Highlight(domRange));
  return true;
}
