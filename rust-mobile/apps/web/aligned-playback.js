// Experimental sentence-level alignment. Audio is never discarded when
// alignment is unavailable; an oversized sentence switches to streaming.
import { utf8RangeToUtf16 } from './word-highlight.js';
const MAX_FRAMES = 24_000 * 20;

function validModelRanges(text, ranges, length) {
  if (!Array.isArray(ranges) || !ranges.length) return false;
  let sourceEnd = 0, frameEnd = 0;
  for (const range of ranges) {
    if (!range || ![range.sourceStart, range.sourceEnd, range.startFrame, range.endFrame].every(Number.isSafeInteger) ||
        range.sourceStart < sourceEnd || !utf8RangeToUtf16(text, range.sourceStart, range.sourceEnd) ||
        range.startFrame < frameEnd || range.endFrame <= range.startFrame || range.endFrame > length) return false;
    sourceEnd = range.sourceEnd;
    frameEnd = range.endFrame;
  }
  return true;
}

// Validate before buffering or scheduling any part of a model chunk. A NaN
// or infinity is not usable speech and must not reach Web Audio or CTC.
export function validatePcmChunk(pcm) {
  for (let i = 0; i < pcm.length; i++) {
    if (!Number.isFinite(pcm[i])) throw new Error('Speech synthesis produced invalid audio');
  }
}

function join(chunks, length) {
  const out = new Float32Array(length);
  let offset = 0;
  for (const chunk of chunks) { out.set(chunk, offset); offset += chunk.length; }
  return out;
}

export async function alignPreparedSentence(text, chunks, getAligner, signal) {
  const length = chunks.reduce((frames, { pcm }) => frames + pcm.length, 0);
  if (length < 600 || length > MAX_FRAMES || signal.aborted) return null;
  const aligner = await getAligner();
  if (signal.aborted) return null;
  // The aligner copies before transfer. Keep the original playback PCM.
  const pcm = chunks.length === 1 ? chunks[0].pcm : join(chunks.map(chunk => chunk.pcm), length);
  const ranges = await aligner.align(text, pcm, { signal });
  return !signal.aborted && validModelRanges(text, ranges, length) ? ranges : null;
}

export async function playAlignedSegments({ segments, model, signal, isCurrent, getAligner, setStream, enqueue, beforeSegment = () => true, afterSegment = () => {} }) {
  let index = 0;
  let persistentWarning = null;
  const iterator = segments[Symbol.iterator]();
  while (isCurrent()) {
    const item = iterator.next();
    if (item.done) break;
    const segment = item.value;
    const segmentIndex = index++;
    const text = typeof segment === 'string' ? segment : segment.text;
    if (!text) continue;
    if (!await beforeSegment(segment) || !isCurrent()) return;
    if (typeof model.streamAligned === 'function') {
      const stream = model.streamAligned(text, { signal });
      setStream(stream);
      let first = true;
      try {
      for await (const { pcm, timing } of stream) {
        if (!isCurrent()) return;
        if (!(pcm instanceof Float32Array) || !pcm.length || pcm.length > MAX_FRAMES) throw new Error('Speech synthesis produced an unsupported audio chunk');
        validatePcmChunk(pcm);
        const ranges = model.sampleRate === 24_000 && validModelRanges(text, timing?.ranges, pcm.length) ? timing.ranges : null;
        const warning = model.sampleRate !== 24_000 ? 'Word highlighting unavailable: the voice must use 24 kHz audio.' :
          ranges ? (typeof timing.warning === 'string' ? timing.warning : null) : 'Word highlighting unavailable for this sentence.';
        await enqueue(segmentIndex, segment, pcm, ranges, first, warning);
        first = false;
      }
      } catch (error) {
        if (!first && isCurrent() && !signal.aborted) {
          throw new Error(`Speech stopped before the sentence finished: ${error?.message ?? error}`);
        }
        throw error;
      }
      if (isCurrent() && first) throw new Error('Speech synthesis produced no audio');
      if (isCurrent()) afterSegment(segment);
      continue;
    }
    if (typeof model.synthesizeAligned === 'function') {
      // Leokani returns complete sentence PCM and model-duration estimates in
      // one worker response; no second acoustic alignment is inferred.
      setStream({ cancel: () => model.close?.() });
      const { pcm, timing } = await model.synthesizeAligned(text, { signal });
      if (!isCurrent()) return;
      if (!(pcm instanceof Float32Array) || !pcm.length) throw new Error('Speech synthesis produced no audio');
      if (pcm.length > MAX_FRAMES) throw new Error('Speech synthesis produced an unsupported sentence length');
      validatePcmChunk(pcm);
      const ranges = model.sampleRate === 24_000 && validModelRanges(text, timing?.ranges, pcm.length) ? timing.ranges : null;
      const warning = model.sampleRate !== 24_000 ? 'Word highlighting unavailable: the voice must use 24 kHz audio.' :
        ranges ? (typeof timing.warning === 'string' ? timing.warning : null) : 'Word highlighting unavailable for this sentence.';
      await enqueue(segmentIndex, segment, pcm, ranges, true, warning);
      if (isCurrent()) afterSegment(segment);
      continue;
    }
    const stream = model.stream(text, { signal, backpressure: true });
    setStream(stream);
    if (model.sampleRate !== 24_000) persistentWarning = 'Word highlighting unavailable: the voice must use 24 kHz audio.';
    let ranges = model.asrRanges?.(text) ?? null;
    let warning = ranges ? null : persistentWarning;
    let chunks = [], length = 0, streaming = !!warning, first = true, hadPcm = false;
    try {
    for await (const pcm of stream) {
      if (!isCurrent()) return;
      if (!pcm.length) continue;
      validatePcmChunk(pcm);
      hadPcm = true;
      if (!streaming && length + pcm.length > MAX_FRAMES) {
        // Do not continue accumulating an unbounded phrase. The already
        // generated samples are delivered exactly once before later chunks.
        streaming = true;
        warning = 'Word highlighting unavailable for a sentence longer than 20 seconds.';
        if (length) { await enqueue(segmentIndex, segment, join(chunks, length), null, first, warning); first = false; }
        chunks = [];
      }
      if (streaming) {
        // The current Phonon stream emits short frames, but still bound each
        // scheduled buffer if a backend ever delivers a much larger chunk.
        for (let offset = 0; offset < pcm.length && isCurrent(); offset += MAX_FRAMES) {
          await enqueue(segmentIndex, segment, pcm.subarray(offset, offset + MAX_FRAMES), null, first, warning);
          first = false;
        }
      } else {
        chunks.push(pcm);
        length += pcm.length;
      }
      if (!isCurrent()) return;
    }
    } catch (error) {
      // If synthesis failed after producing a partial sentence, preserve that
      // exact audio before surfacing the failure; no word times are guessed.
      if (isCurrent() && !streaming && length) {
        await enqueue(segmentIndex, segment, join(chunks, length), null, true,
          warning ?? 'Word highlighting unavailable for incomplete speech.');
      }
      throw error;
    }
    if (!isCurrent()) return;
    if (!hadPcm) throw new Error('Speech synthesis produced no audio');
    if (!streaming && length) {
      const pcm = join(chunks, length);
      try {
        if (!ranges) {
          const aligner = await getAligner();
          if (!isCurrent()) return;
          const result = await aligner.align(text, pcm, { signal });
          if (validModelRanges(text, result, pcm.length)) ranges = result;
        }
      } catch (error) {
        if (!isCurrent() || signal.aborted) return;
        // Retain exact generated audio even when model assets, mapping, or
        // CTC fail. Never invent timings for the sentence.
        warning = `Word highlighting unavailable: ${error?.message ?? error}`;
        if (/model|worker|fetch|runtime|checksum|not available/i.test(String(error?.message ?? error))) persistentWarning = warning;
      }
      if (!isCurrent()) return;
      await enqueue(segmentIndex, segment, pcm, ranges, true, warning);
    }
    if (isCurrent()) afterSegment(segment);
  }
}
