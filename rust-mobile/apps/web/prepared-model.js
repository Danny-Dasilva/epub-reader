import { defaultGenerationSpeed } from './generation-speed.js';

// The cache is cleared on book/voice changes by the reader. Timed and
// untimed Leokani requests have separate keys so a later highlighting request
// never mistakes unaligned audio for word timing.
export const preparedKey = (voice, text, aligned = true, generationSpeed = defaultGenerationSpeed(voice)) =>
  voice === 'sky' || voice === 'paradee' ? `\0${voice}-speed\0${generationSpeed}\0${text}` :
  voice === 'leokani' ? `\0leokani-speed\0${generationSpeed}\0${aligned ? 'timed' : 'untimed'}\0${text}` : `${voice}\0${text}`;

export function withPreparedAudio(model, cache, voice, generationSpeed = defaultGenerationSpeed(voice)) {
  const find = (text, aligned) => model.sampleRate === 24_000
    ? cache.get(preparedKey(voice, text, true, generationSpeed)) ?? (!aligned ? cache.get(preparedKey(voice, text, false, generationSpeed)) : null)
    : null;
  const cachedStream = (entry, signal, aligned) => {
    let cancelled = false;
    return {
      cancel() { cancelled = true; },
      async *[Symbol.asyncIterator]() {
        for (const chunk of entry.chunks) {
          if (cancelled || signal?.aborted) return;
          yield aligned ? chunk : chunk.pcm;
        }
      },
    };
  };
  return {
    sampleRate: model.sampleRate,
    asrRanges(text) { return voice === 'leokani' ? null : find(text, true)?.asr ?? null; },
    // A synthesize-only backend is cancelled through this wrapper. Preserve
    // its cleanup hook rather than leaving the active request running.
    ...(typeof model.close === 'function' ? { close: () => model.close() } : {}),
    stream(text, options) {
      const entry = find(text, false);
      return entry ? cachedStream(entry, options.signal, false) : model.stream(text, options);
    },
    ...(typeof model.streamAligned === 'function' ? {
      streamAligned(text, options) {
        const entry = find(text, true);
        return entry ? cachedStream(entry, options.signal, true) : model.streamAligned(text, options);
      },
    } : {}),
    ...(typeof model.synthesizeAligned === 'function' && typeof model.streamAligned !== 'function' ? {
      synthesizeAligned: (text, options) => model.synthesizeAligned(text, options),
    } : {}),
  };
}
