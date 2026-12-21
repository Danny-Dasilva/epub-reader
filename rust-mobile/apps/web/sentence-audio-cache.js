const MAX_TIMING_CHARS = 262_144;

function encodeAsr(ranges, frames) {
  if (!Array.isArray(ranges) || !ranges.length) return null;
  let sourceEnd = 0, frameEnd = 0;
  const words = [];
  for (const range of ranges) {
    if (!range) return null;
    const { sourceStart, sourceEnd: end, startFrame, endFrame } = range;
    if (![sourceStart, end, startFrame, endFrame].every(Number.isSafeInteger) ||
        sourceStart < sourceEnd || end <= sourceStart || startFrame < frameEnd ||
        endFrame <= startFrame || endFrame > frames) return null;
    sourceEnd = end;
    frameEnd = endFrame;
    words.push({ sourceStart, sourceEnd, startFrame, endFrame });
  }
  const encoded = JSON.stringify(words);
  return encoded.length <= MAX_TIMING_CHARS ? encoded : null;
}

// Bounded PCM for the open book. Disk entries must pass the same admission
// checks before callers report them as retained.
export class SentenceAudioCache {
  constructor(maxBytes = 8 * 1024 * 1024, maxEntries = 256) {
    if (!Number.isSafeInteger(maxBytes) || maxBytes <= 0) throw new RangeError('Invalid cache size');
    if (!Number.isSafeInteger(maxEntries) || maxEntries <= 0) throw new RangeError('Invalid cache entry limit');
    this.maxBytes = maxBytes;
    this.maxEntries = maxEntries;
    this.bytes = 0;
    this.entries = new Map();
    this.epoch = 0;
  }

  clear() { this.entries.clear(); this.bytes = 0; this.epoch++; }
  get(key) { return this.entries.get(key) ?? null; }

  async restore(key, read, signal, protectedKeys = null, confirmSaved) {
    const epoch = this.epoch;
    try {
      const saved = await read(key);
      const chunks = Array.isArray(saved) ? saved : saved?.chunks;
      if (!chunks || signal.aborted || epoch !== this.epoch) return null;
      if (this.get(key)) return 'retained';
      let overflow;
      const result = this.admit(key, chunks, epoch, protectedKeys, entry => { overflow = entry; }, saved?.asr);
      if (result === 'retained' || result === 'full') {
        const entry = overflow ?? this.get(key);
        confirmSaved?.(key, entry.frames, !!entry.asr);
        return result;
      }
      return null;
    } catch {
      return null;
    }
  }

  retainAsr(key, entry, ranges) {
    // The ranges refer to these exact samples. A reset or replacement always
    // invalidates a result that arrived from a different PCM entry.
    if (!entry || this.entries.get(key) !== entry || !Array.isArray(ranges) || !ranges.length) return false;
    if (entry.asr) return true;
    const metadata = encodeAsr(ranges, entry.frames);
    if (!metadata) return false;
    const bytes = metadata.length * 2;
    if (this.bytes + bytes > this.maxBytes) return false;
    entry.asr = JSON.parse(metadata);
    entry.bytes += bytes;
    this.bytes += bytes;
    return true;
  }

  put(key, chunks, epoch, protectedKeys = null) {
    return this.admit(key, chunks, epoch, protectedKeys) === 'retained';
  }

  // Only a completed, valid generation may be committed. Distinguish a
  // sentence that cannot fit even in an empty cache from temporary pressure.
  admit(key, chunks, epoch, protectedKeys = null, onFull = null, asr = null) {
    if (epoch !== this.epoch || typeof key !== 'string' || !key ||
        !Array.isArray(chunks) || !chunks.length) return 'invalid';
    if (key.length > 16_384 || chunks.length > 1024) return 'too-large';
    let size = 0, timingChars = 0;
    for (const chunk of chunks) {
      if (!(chunk?.pcm instanceof Float32Array) || !chunk.pcm.length) return 'invalid';
      size += chunk.pcm.byteLength;
      if (!Number.isSafeInteger(size) || size > this.maxBytes) return 'too-large';
      if (chunk.timing != null) {
        let encoded;
        try { encoded = JSON.stringify(chunk.timing); } catch { return 'invalid'; }
        if (typeof encoded !== 'string') return 'invalid';
        timingChars += encoded.length;
        if (timingChars > MAX_TIMING_CHARS) return 'too-large';
      }
      for (const sample of chunk.pcm) if (!Number.isFinite(sample)) return 'invalid';
    }
    const frames = size / Float32Array.BYTES_PER_ELEMENT;
    size += timingChars * 2; // account for serialized UTF-16 timing metadata
    if (!Number.isSafeInteger(size) || size > this.maxBytes) return 'too-large';
    const metadata = encodeAsr(asr, frames);
    const asrBytes = (metadata?.length ?? 0) * 2;
    const timing = metadata && size + asrBytes <= this.maxBytes ? { asr: JSON.parse(metadata) } : {};
    if (timing.asr) size += asrBytes;
    const previous = this.entries.get(key);
    let nextBytes = this.bytes - (previous?.bytes ?? 0) + size;
    let nextCount = this.entries.size + Number(!previous);
    const evictions = [];
    if (protectedKeys && (nextBytes > this.maxBytes || nextCount > this.maxEntries)) {
      for (const [candidate, entry] of this.entries) {
        if (candidate === key || protectedKeys.has(candidate)) continue;
        evictions.push(candidate);
        nextCount--;
        nextBytes -= entry.bytes;
        if (nextBytes <= this.maxBytes && nextCount <= this.maxEntries) break;
      }
    }
    // Plan the eviction before changing the cache. An entry that cannot fit
    // must leave the current audio and its timings available for Play.
    if (nextBytes > this.maxBytes || nextCount > this.maxEntries) {
      onFull?.({ chunks, bytes: size, frames, ...timing });
      return 'full';
    }
    const retained = chunks.map(chunk => ({
      pcm: chunk.pcm.slice(),
      timing: chunk.timing == null ? null : JSON.parse(JSON.stringify(chunk.timing)),
    }));
    for (const candidate of evictions) this.entries.delete(candidate);
    this.entries.set(key, { chunks: retained, bytes: size, frames, ...timing });
    this.bytes = nextBytes;
    return 'retained';
  }
}

// Collect references only until a complete sentence is confirmed. Oversized
// or fragmented sentences are dropped rather than blocking playback.
export class SentenceCapture {
  constructor(cache, key) {
    this.cache = cache;
    this.key = key;
    this.epoch = cache.epoch;
    this.chunks = cache.get(key) ? null : [];
    this.bytes = 0;
  }
  add(pcm, timing = null) {
    if (!this.chunks) return;
    this.bytes += pcm.byteLength;
    if (this.chunks.length >= 1024 || this.bytes > this.cache.maxBytes - this.cache.bytes) {
      this.chunks = null;
      return;
    }
    this.chunks.push({ pcm, timing });
  }
  finish() {
    return !!this.chunks && this.cache.put(this.key, this.chunks, this.epoch);
  }
}
