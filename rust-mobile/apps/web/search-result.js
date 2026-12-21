import { utf8RangeToUtf16 } from './word-highlight.js';

const segmenter = typeof Intl.Segmenter === 'function' ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : null;
const characters = text => segmenter ? Array.from(segmenter.segment(text), item => item.segment) : Array.from(text);

// Rust search ranges are UTF-8 bytes. Do not mark an invalid grapheme range or
// inject source text as markup; callers render strings with text nodes.
export function searchExcerpt(text, start, end, context = 30) {
  const range = utf8RangeToUtf16(text, start, end);
  if (!range) {
    const chars = characters(text);
    return { prefix: chars.slice(0, context * 2).join('') + (chars.length > context * 2 ? '…' : ''), match: '', suffix: '' };
  }
  const before = characters(text.slice(0, range[0]));
  const after = characters(text.slice(range[1]));
  return {
    prefix: (before.length > context ? '…' : '') + before.slice(-context).join(''),
    match: text.slice(range[0], range[1]),
    suffix: after.slice(0, context).join('') + (after.length > context ? '…' : ''),
  };
}
