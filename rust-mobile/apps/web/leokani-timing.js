import { utf8RangeToUtf16 } from './word-highlight.js';

// Leokani's duration head reports 300-sample mel frames, including the
// leading and trailing special tokens. These are model estimates, not
// independently validated acoustic word boundaries.
export function leokaniWordTimings(text, phonemes, provenance, complete, durations, frameCount) {
  const unavailable = { ranges: null, warning: 'Word highlighting unavailable for this sentence.' };
  if (typeof text !== 'string' || typeof phonemes !== 'string' ||
      !Array.isArray(provenance) || !provenance.length || typeof Intl.Segmenter !== 'function') return unavailable;
  const encoder = new TextEncoder();
  const tokens = [...new Intl.Segmenter('en', { granularity: 'grapheme' }).segment(phonemes)];
  if (!durations || durations.length !== tokens.length + 2 || !Number.isSafeInteger(frameCount) || frameCount < 1) return unavailable;
  let total = 0n;
  for (const d of durations) {
    if (typeof d !== 'bigint' || d < 0n) return unavailable;
    total += d;
  }
  if (total !== BigInt(frameCount)) return unavailable;
  let byteOffset = 0, sample = Number(durations[0]) * 300;
  const timedTokens = tokens.map(({ segment }, i) => {
    const start = byteOffset;
    byteOffset += encoder.encode(segment).length;
    const startFrame = sample;
    sample += Number(durations[i + 1]) * 300;
    return { start, end: byteOffset, startFrame, endFrame: sample };
  });
  const totalSamples = frameCount * 300;
  if (!Number.isSafeInteger(sample) || sample > totalSamples) return unavailable;
  const phonemeBytes = encoder.encode(phonemes);
  const boundaries = new Set([0]);
  let byte = 0;
  for (const char of phonemes) { byte += encoder.encode(char).length; boundaries.add(byte); }
  let previousPhonemeEnd = 0, previousSource = null;
  for (const item of provenance) {
    if (!Array.isArray(item?.source) || item.source.length !== 2 || !Array.isArray(item.phonemes) || item.phonemes.length !== 2) return unavailable;
    const [start, end] = item.source, [pStart, pEnd] = item.phonemes;
    if (![start, end, pStart, pEnd].every(Number.isSafeInteger) ||
        !utf8RangeToUtf16(text, start, end) || pStart < previousPhonemeEnd || pStart >= pEnd ||
        pEnd > phonemeBytes.length || !boundaries.has(pStart) || !boundaries.has(pEnd) ||
        (previousSource && start < previousSource[1] && (start !== previousSource[0] || end !== previousSource[1]))) return unavailable;
    previousPhonemeEnd = pEnd;
    previousSource = item.source;
  }
  const ranges = [];
  let omitted = false;
  for (let i = 0; i < provenance.length;) {
    const [sourceStart, sourceEnd] = provenance[i].source;
    let j = i + 1;
    while (j < provenance.length && provenance[j].source[0] === sourceStart && provenance[j].source[1] === sourceEnd) j++;
    let groupStart = null, groupEnd = null, valid = true;
    for (const word of provenance.slice(i, j)) {
      const [start, end] = word.phonemes;
      let expected = start, found = false;
      for (const token of timedTokens) {
        if (token.end <= start) continue;
        if (token.start >= end) break;
        if (token.start !== expected || token.end > end || token.startFrame >= token.endFrame) { valid = false; break; }
        found = true;
        expected = token.end;
        groupStart ??= token.startFrame;
        groupEnd = token.endFrame;
      }
      if (!found || expected !== end) valid = false;
      if (!valid) break;
    }
    if (valid && groupStart !== null && groupEnd <= totalSamples) ranges.push({ sourceStart, sourceEnd, startFrame: groupStart, endFrame: groupEnd });
    else omitted = true;
    i = j;
  }
  return { ranges: ranges.length ? ranges : null,
    warning: !complete || omitted || !ranges.length ? 'Some words in this sentence cannot be highlighted.' : null };
}
