import { SentenceAudioCache } from './sentence-audio-cache.js';

// A single cancellable producer, independent of the playback queue. It never
// retains partial sentences and never claims a completed entry after reset.
export class SentencePreloader {
  constructor(cache, synthesize, refine = null, storage = null) {
    this.cache = cache;
    this.synthesize = synthesize;
    this.refine = refine;
    this.storage = storage;
    this.job = null;
  }

  cancel() {
    const job = this.job;
    this.job = null;
    job?.controller.abort();
  }

  start(segments, onState = () => {}, protect = 0) {
    this.cancel();
    const job = { controller: new AbortController(), epoch: this.cache.epoch };
    this.job = job;
    const current = () => this.job === job && !job.controller.signal.aborted && this.cache.epoch === job.epoch;
    return (async () => {
      try {
        const protectedKeys = protect ? new Set() : null;
        const iterator = segments[Symbol.iterator]();
        const prefix = [];
        for (let count = 0; count < protect; count++) {
          const item = iterator.next();
          if (item.done) break;
          prefix.push(item.value);
          if (item.value.spareCapacityOnly) break;
          protectedKeys.add(item.value.key);
        }
        function* ordered() {
          try {
            yield* prefix;
            for (let item = iterator.next(); !item.done; item = iterator.next()) yield item.value;
          } finally {
            iterator.return?.();
          }
        }
        let processed = 0;
        for (const segment of ordered()) {
          if (!current()) break;
          processed++;
          if (!this.cache.get(segment.key)) {
            const evictable = segment.spareCapacityOnly ? null : protectedKeys;
            const confirmSaved = (key, frames, asr) => this.storage.observe?.(segment, key, frames, asr);
            if (this.storage) {
              const restored = await this.cache.restore(segment.key, this.storage.read, job.controller.signal, evictable, confirmSaved);
              if (!current()) break;
              if (restored) {
                // A validated disk record remains available for a seek.
                onState({ phase: restored === 'full' ? 'saved' : restored, segment });
                continue;
              }
            }
            onState({ phase: 'preparing', segment });
            if (!current()) break;
            const chunks = [];
            let bytes = 0;
            let unpronounceable = false;
            let overLimit = false;
            try {
              for await (const chunk of this.synthesize(segment, job.controller.signal)) {
                if (!current()) break;
                if (!(chunk?.pcm instanceof Float32Array) || !chunk.pcm.length) throw new Error('Invalid prepared audio');
                bytes += chunk.pcm.byteLength;
                // Stop before retaining oversized or excessively fragmented audio.
                if (bytes > this.cache.maxBytes || chunks.length >= 1024) {
                  overLimit = true;
                  break;
                }
                chunks.push(chunk);
              }
            } catch (error) {
              if (error?.message !== 'no pronounceable text') throw error;
              unpronounceable = true;
            }
            if (!current()) break;
            if (!overLimit && (unpronounceable || !chunks.length)) {
              onState({ phase: 'unavailable', segment });
              continue;
            }
            let overflow;
            const result = overLimit ? 'too-large' : this.cache.admit(segment.key, chunks, job.epoch, evictable,
              entry => { overflow = entry; });
            const options = { evict: !segment.spareCapacityOnly };
            if (result !== 'retained') {
              if (result === 'full' && this.storage) {
                const saved = await this.storage.save(segment.key, overflow, options).catch(() => false);
                if (!current()) break;
                if (saved) confirmSaved(segment.key, overflow.frames);
                // Another tab may have written the key while we synthesized.
                // Check the record before counting it as prepared.
                const stored = saved ? 'full' :
                  await this.cache.restore(segment.key, this.storage.read, job.controller.signal, evictable, confirmSaved);
                if (!current()) break;
                if (stored) {
                  onState({ phase: stored === 'full' ? 'saved' : stored, segment });
                  continue;
                }
              }
              const phase = result === 'invalid' ? 'unavailable' : result;
              onState({ phase, segment, minimumFrames: phase === 'too-large' ? bytes / Float32Array.BYTES_PER_ELEMENT : undefined });
              if (result === 'full') break;
              continue;
            }
            if (this.storage) {
              const entry = this.cache.get(segment.key);
              const saved = await this.storage.save(segment.key, entry, options).catch(() => false);
              if (!current()) break;
              if (saved) confirmSaved(segment.key, entry.frames);
            }
          }
          onState({ phase: 'retained', segment });
        }
        // Optional alignment walks prepared audio after PCM preparation.
        // Loading the aligner must not hold up the ready-audio count. Callers
        // that request refinement supply a repeatable iterable.
        if (this.refine && current() && processed) {
          let diskCache;
          const restoreForAlignment = async segment => {
            diskCache ??= new SentenceAudioCache(this.cache.maxBytes, 1);
            diskCache.clear();
            await diskCache.restore(segment.key, this.storage.read, job.controller.signal, null,
              (key, frames, asr) => this.storage.observe?.(segment, key, frames, asr));
            return diskCache;
          };
          for (const segment of segments) {
            if (!current() || processed === 0) break;
            processed--;
            let source = this.cache;
            if (!source.get(segment.key) && this.storage) {
              // Refine one saved sentence at a time without displacing the
              // working audio around the selected sentence.
              source = await restoreForAlignment(segment);
              if (!current()) break;
            }
            const before = source.get(segment.key);
            if (!before) continue;
            const alreadyAligned = !!before.asr;
            if (!alreadyAligned && (!await this.refine(segment, job.controller.signal, source) || !current())) continue;
            const entry = source.get(segment.key);
            if (!alreadyAligned && entry?.asr && this.storage) {
              const saved = await this.storage.save(segment.key, entry, { evict: false }).catch(() => false);
              if (!current()) break;
              if (saved) this.storage.observe?.(segment, segment.key, entry.frames, true);
              if (!saved && source === diskCache) {
                // Another tab may have saved the alignment first.
                await restoreForAlignment(segment);
                if (!current()) break;
                if (!diskCache.get(segment.key)?.asr) continue;
              }
            }
            onState({ phase: 'aligned', segment });
          }
        }
      } catch (error) {
        if (current()) onState({ phase: 'error', error });
      } finally {
        if (this.job === job) { this.job = null; onState({ phase: 'stopped' }); }
      }
    })();
  }
}
