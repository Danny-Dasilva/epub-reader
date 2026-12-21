// Whole-utterance Phonon CTC alignment. Source ranges are UTF-8 bytes and
// audio ranges are half-open 24 kHz sample frames, not speaker timestamps.
import { CtcInference } from './ctc-inference.js';

// Exact vocabulary paired with the pinned unsigned CTC model. Token IDs are
// intentionally explicit so an absent or replaced vocabulary cannot silently
// create plausible-looking highlights.
const VOCAB = Object.freeze({
  "'": 27, '|': 4, A: 7, B: 24, C: 19, D: 14, E: 5, F: 20, G: 21,
  H: 11, I: 10, J: 29, K: 26, L: 15, M: 17, N: 9, O: 8, P: 23,
  Q: 30, R: 13, S: 12, T: 6, U: 16, V: 25, W: 18, X: 28, Y: 22, Z: 31,
});
const MAX_SAMPLES = 24_000 * 20;
const MAX_TEXT_BYTES = 65_536;
const MAX_TOKENS = 4096;
const HOP = 480; // 320 samples at 16 kHz expressed at 24 kHz.

function checkAbort(signal) {
  if (signal?.aborted) throw new DOMException('Alignment cancelled', 'AbortError');
}

function sourceWords(core, text, voice) {
  // Avoid allocating an unbounded UTF-8 copy before enforcing the byte cap.
  if (text.length > MAX_TEXT_BYTES) throw new Error('invalid alignment text length');
  const encoded = new TextEncoder().encode(text);
  if (!encoded.length || encoded.length > MAX_TEXT_BYTES) throw new Error('invalid alignment text length');
  const words = JSON.parse(voice === 'paradee' ? core.paradee_transcript_json(text) : core.phonon_transcript_json(text));
  if (voice === 'paradee' && Array.isArray(words) && !words.length) return null;
  if (!Array.isArray(words) || !words.length || words.length > MAX_TOKENS) throw new Error('invalid aligned transcript');
  const decoder = new TextDecoder('utf-8', { fatal: true });
  const tokens = [], spans = [];
  let previous = null;
  for (const word of words) {
    if (!word || typeof word.spoken !== 'string' || !/^[a-z][a-z']*$/.test(word.spoken) ||
        !Array.isArray(word.source) || word.source.length !== 2 ||
        !word.source.every(Number.isSafeInteger)) throw new Error('invalid spoken word mapping');
    const [start, end] = word.source;
    if (start < 0 || start >= end || end > encoded.length) throw new Error('source range outside text');
    try { decoder.decode(encoded.subarray(start, end)); }
    catch { throw new Error('source range splits UTF-8'); }
    if (previous && (start !== previous[0] || end !== previous[1]) && start < previous[1]) {
      throw new Error('unordered or partially overlapping source ranges');
    }
    previous = [start, end];
    if (tokens.length) tokens.push(VOCAB['|']);
    const first = tokens.length;
    for (const character of word.spoken.toUpperCase()) {
      const token = VOCAB[character];
      if (!Number.isInteger(token)) throw new Error('unsupported CTC character');
      tokens.push(token);
      if (tokens.length > MAX_TOKENS) throw new Error('transcript is too long to align');
    }
    spans.push({ first, end: tokens.length, sourceStart: start, sourceEnd: end });
  }
  return { tokens: Uint32Array.from(tokens), spans };
}

export class WordAligner {
  constructor({ core, inference = new CtcInference() }) {
    if (!core || typeof core.phonon_transcript_json !== 'function' ||
        typeof core.ctc_preprocess_24khz !== 'function' || typeof core.ctc_align_json !== 'function') {
      throw new TypeError('alignment requires the initialized Rust web core');
    }
    this.core = core;
    this.inference = inference;
  }

  /** Load the acoustic model before PCM arrives, without decoding any audio. */
  async prepare({ signal } = {}) {
    checkAbort(signal);
    await this.inference.prepare({ signal });
    checkAbort(signal);
  }

  async align(text, pcm24, { signal, voice } = {}) {
    checkAbort(signal);
    if (typeof text !== 'string' || !(pcm24 instanceof Float32Array) ||
        pcm24.length < 600 || pcm24.length > MAX_SAMPLES || pcm24.some(value => !Number.isFinite(value))) {
      throw new Error('expected text and finite 24 kHz PCM of 25 ms to 20 seconds');
    }
    const transcript = sourceWords(this.core, text, voice);
    if (!transcript) return [];
    const { tokens, spans } = transcript;
    checkAbort(signal);
    const input = this.core.ctc_preprocess_24khz(pcm24);
    checkAbort(signal);
    const { frames, vocab, scores } = await this.inference.infer(input, { signal });
    checkAbort(signal);
    if (!Number.isSafeInteger(frames) || frames < 1 || frames > 1000 || vocab !== 32 ||
        !(scores instanceof Float32Array) || scores.length !== frames * vocab ||
        scores.some(value => !Number.isFinite(value))) throw new Error('invalid CTC model output');
    const decoded = JSON.parse(this.core.ctc_align_json(scores, vocab, tokens, 0));
    if (!Array.isArray(decoded) || decoded.length !== tokens.length) throw new Error('invalid CTC token alignment');
    let last = 0;
    for (const range of decoded) {
      if (!Array.isArray(range) || range.length !== 2 || !range.every(Number.isSafeInteger) ||
          range[0] < last || range[0] >= range[1] || range[1] > frames) throw new Error('invalid CTC token frames');
      last = range[1];
    }
    const result = [];
    for (const span of spans) {
      const startFrame = Math.min(pcm24.length, decoded[span.first][0] * HOP);
      const endFrame = Math.min(pcm24.length, decoded[span.end - 1][1] * HOP);
      if (startFrame >= endFrame || (result.length && startFrame < result[result.length - 1].endFrame)) {
        throw new Error('invalid aligned word frames');
      }
      const lastWord = result[result.length - 1];
      if (lastWord && lastWord.sourceStart === span.sourceStart && lastWord.sourceEnd === span.sourceEnd) {
        lastWord.endFrame = endFrame;
      } else {
        result.push({ sourceStart: span.sourceStart, sourceEnd: span.sourceEnd, startFrame, endFrame });
      }
    }
    checkAbort(signal);
    return result;
  }

  close() { this.inference.close(); }
}
