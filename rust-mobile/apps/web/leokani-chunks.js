import { utf8RangeToUtf16 } from './word-highlight.js';

const encoder = new TextEncoder();
const separator = s => [...s].every(c => /\s/u.test(c) || /^[!"#$%&'()*+,\-./:;<=>?@[\\\]^_`{|}~]$/.test(c) || '—–‘’“”…'.includes(c));

// A complete source mapping is required before any chunk can claim word timing.
// The phoneme stream itself is never modified when mapping is unavailable.
function completeMapping(source, phonemes, mappings) {
  if (!Array.isArray(mappings) || !mappings.length) return false;
  let lastSource = null, lastPhoneme = 0;
  for (const word of mappings) {
    const s = word?.source, p = word?.phonemes;
    if (!Array.isArray(s) || s.length !== 2 || !Array.isArray(p) || p.length !== 2 ||
        ![...s, ...p].every(Number.isSafeInteger) || !utf8RangeToUtf16(source, ...s) ||
        !utf8RangeToUtf16(phonemes, ...p) || p[0] < lastPhoneme ||
        (lastSource && s[0] < lastSource[1] && (s[0] !== lastSource[0] || s[1] !== lastSource[1]))) return false;
    lastSource = s; lastPhoneme = p[1];
  }
  for (const [text, field] of [[source, 'source'], [phonemes, 'phonemes']]) {
    let byte = 0, index = 0;
    for (const { segment } of new Intl.Segmenter('en', { granularity: 'grapheme' }).segment(text)) {
      const end = byte + encoder.encode(segment).length;
      while (index < mappings.length && mappings[index][field][1] <= byte) index++;
      const range = mappings[index]?.[field];
      if (!(range && range[0] <= byte && end <= range[1]) && !separator(segment)) return false;
      byte = end;
    }
  }
  return true;
}

// Split only at whitespace and never within a mapped pronunciation or a
// source group. Limits include model input graphemes but exclude the two BOS/
// EOS tokens. Unknown graphemes fail instead of being silently omitted.
export function planLeokaniChunks(source, phonemes, vocab, provenance, complete, limit = 400, protectedWords = null) {
  if (typeof source !== 'string' || typeof phonemes !== 'string' || !Number.isInteger(limit) || limit < 1 || typeof Intl.Segmenter !== 'function') throw Error('Invalid Leokani chunk request');
  const mapped = complete === true && completeMapping(source, phonemes, provenance);
  // During an adaptive retry, these are already-validated mappings from the
  // parent plan, shifted to this slice. They protect source groups even when
  // the slice itself cannot establish complete whole-sentence provenance.
  const words = mapped ? provenance : (protectedWords ?? []);
  const candidates = [];
  let byte = 0, tokenCount = 0, previousNonSpace = '', wi = 0;
  for (const part of new Intl.Segmenter('en', { granularity: 'grapheme' }).segment(phonemes)) {
    const { segment, index } = part;
    if (!Object.hasOwn(vocab, segment)) throw Error(`Leokani cannot pronounce a phoneme in this sentence (${segment})`);
    const end = index + segment.length, endByte = byte + encoder.encode(segment).length;
    tokenCount++;
    if (/^\s+$/u.test(segment)) {
      while (wi < words.length && words[wi].phonemes[1] <= endByte) wi++;
      const next = words[wi], previous = words[wi - 1];
      const insideWord = next && next.phonemes[0] < endByte && endByte < next.phonemes[1];
      const insideGroup = previous && next && previous.source[0] === next.source[0] && previous.source[1] === next.source[1];
      if (!insideWord && !insideGroup) candidates.push({ end, endByte, count: tokenCount, punctuation: /[,;:.!?—]/u.test(previousNonSpace) });
    } else previousNonSpace = [...segment].at(-1);
    byte = endByte;
  }
  if (!tokenCount) throw Error('No recognized Leokani phonemes');
  const chunks = [];
  let start = 0, startByte = 0, count = 0, firstCandidate = 0;
  while (tokenCount - count > limit) {
    while (firstCandidate < candidates.length && candidates[firstCandidate].count <= count) firstCandidate++;
    let eligible, preferred;
    for (let index = firstCandidate; index < candidates.length; index++) {
      const candidate = candidates[index], length = candidate.count - count;
      if (length > limit) break;
      eligible = candidate;
      if (candidate.punctuation && length >= Math.ceil(limit / 2)) preferred = candidate;
    }
    const cut = preferred ?? eligible;
    if (!cut) throw Error('Leokani phrase has no safe word boundary within its token limit');
    chunks.push({ start, end: cut.end, startByte, endByte: cut.endByte });
    start = cut.end; startByte = cut.endByte; count = cut.count;
  }
  chunks.push({ start, end: phonemes.length, startByte, endByte: byte });
  return { chunks, mapped };
}
