import { PresentedAudioClock } from './audio-clock.js';
import { alignPreparedSentence, playAlignedSegments, validatePcmChunk } from './aligned-playback.js';
import { ChapterGate } from './chapter-gate.js';
import { LeokaniClient } from './leokani-client.js';
import { SkyClient, ParadeeClient } from './sky-client.js';
import { SentenceAudioCache, SentenceCapture } from './sentence-audio-cache.js';
import { SentencePreloader } from './sentence-preloader.js';
import { preparedKey, withPreparedAudio } from './prepared-model.js';
import { planRateChange, mapRetimedTime } from './rate-retiming.js';
import { stretchTempo } from './tempo.js';
import { defaultGenerationSpeed, GENERATION_SPEED_PRESETS, supportsGenerationSpeed } from './generation-speed.js';

const RUNNING_AHEAD_SECONDS = 5;
const PAUSED_AHEAD_BYTES = 8 * 1024 * 1024;
const PAUSED_MAX_SOURCES = 256;
const FIRST_AUDIO_WAIT_SECONDS = 2;
const BUFFER_DRAIN_WAIT_SECONDS = 0.5;
const HIGHLIGHT_POLL_MS = 25;
const WORKER_VOICES = new Map([
  ['sky', { Client: SkyClient, label: 'Sky voice' }],
  ['leokani', { Client: LeokaniClient, label: 'Leokani voice' }],
  ['paradee', { Client: ParadeeClient, label: 'Paradee voice' }],
]);

function highlightDelay(seconds) {
  return Math.max(1, Math.min(HIGHLIGHT_POLL_MS, Math.ceil(seconds * 1000)));
}

// A paused session may continue preparing, but the scheduled Web Audio graph
// must remain bounded. This is a horizon bound, not a total heap measurement.
export function shouldWaitForQueue(context, next, duration, sampleRate, sourceCount, rate = 1) {
  // An interrupted context has a stopped clock too, but it was not paused
  // by the reader. Keep the shorter running horizon while bounding the node
  // count until the browser resumes or the user cancels the session.
  if (context.state === 'interrupted') {
    return sourceCount >= PAUSED_MAX_SOURCES || next + duration > context.currentTime + RUNNING_AHEAD_SECONDS;
  }
  if (context.state !== 'suspended' || !Number.isFinite(sampleRate) || sampleRate <= 0 || !Number.isFinite(duration)) {
    return next > context.currentTime + RUNNING_AHEAD_SECONDS;
  }
  // Keep the original PCM for future speed changes and a buffer for output.
  const seconds = PAUSED_AHEAD_BYTES / (sampleRate * Float32Array.BYTES_PER_ELEMENT * (rate + 1));
  return sourceCount >= PAUSED_MAX_SOURCES || next + duration > context.currentTime + seconds;
}

export function voiceProgressPercent(progress) {
  const { loaded, total } = progress ?? {};
  return Number.isFinite(loaded) && Number.isFinite(total) && total > 0
    ? Math.round(Math.max(0, Math.min(1, loaded / total)) * 100) : null;
}

export function formatVoiceProgress(progress) {
  const name = typeof progress?.file === 'string' && progress.file ? progress.file : 'voice';
  const percent = voiceProgressPercent(progress);
  return `Loading ${name}${percent === null ? '…' : ` ${percent}%`}`;
}

// The audio clock cannot advance while suspended. Park clock-dependent work
// until resume or cancellation instead of repeatedly scheduling timers.
export function waitForHighlightClock(context, signal, intervalMs = HIGHLIGHT_POLL_MS) {
  if (signal.aborted) return Promise.resolve();
  if ((context.state !== 'suspended' && context.state !== 'interrupted') ||
      typeof context.addEventListener !== 'function') {
    return new Promise(resolve => setTimeout(resolve, intervalMs));
  }
  return new Promise(resolve => {
    const finish = () => {
      context.removeEventListener('statechange', changed);
      signal.removeEventListener('abort', finish);
      resolve();
    };
    const changed = () => {
      if (context.state !== 'suspended' && context.state !== 'interrupted') finish();
    };
    context.addEventListener('statechange', changed);
    signal.addEventListener('abort', finish, { once: true });
    if (signal.aborted) finish();
    else changed(); // handle a resume racing listener registration
  });
}

/** Streaming browser Phonon playback. No word timestamps are inferred. */
export class SpeechPlayer {
  constructor(report, options = {}, preparedStorage = null) {
    this.report = report;
    this.options = options;
    this.generation = 0;
    this.sources = new Set();
    this.control = Promise.resolve();
    this.volume = 1;
    this.rate = 1;
    this.generationSpeeds = new Map();
    const deviceMemory = globalThis.navigator?.deviceMemory;
    this.prepared = new SentenceAudioCache(undefined, deviceMemory > 0 && deviceMemory < 4 ? 50 : 100);
    this.preparedStorage = preparedStorage;
    this.savingPrepared = null;
    this.modelLoading = false;
    this.modelProgress = null;
    this.modelProgressListeners = new Set();
  }

  loadPhonon(onProgress, signal) {
    if (!this.modelPromise) {
      this.modelLoading = true;
      this.modelProgress = null;
      this.modelPromise = import('./vendor/phonon-tts/index.js').then(({ PhononTTS }) =>
        PhononTTS.load({ lang: 'en', ...this.options, onProgress: progress => {
          this.modelProgress = progress;
          for (const listener of this.modelProgressListeners) { try { listener(progress); } catch {} }
        } }),
      ).then(model => { this.modelLoading = false; return model; }, error => {
        this.modelLoading = false; this.modelPromise = null; throw error;
      });
    }
    if (typeof onProgress !== 'function' || !this.modelLoading || signal?.aborted) return this.modelPromise;
    this.modelProgressListeners.add(onProgress);
    const cleanup = () => { this.modelProgressListeners.delete(onProgress); signal?.removeEventListener('abort', cleanup); };
    signal?.addEventListener('abort', cleanup, { once: true });
    if (signal?.aborted) cleanup();
    else if (this.modelProgress) { try { onProgress(this.modelProgress); } catch {} }
    return this.modelPromise.then(model => { cleanup(); return model; }, error => { cleanup(); throw error; });
  }

  cancelPreloading() { this.preloader?.cancel(); this.preloader = null; }
  clearPrepared() { this.cancelPreloading(); this.prepared.clear(); }
  hasPrepared(voice, text, aligned = true) {
    return this.preparedDuration(voice, text, aligned) !== null;
  }
  preparedDuration(voice, text, aligned = true) {
    const speed = this.generationSpeed(voice);
    const entry = this.prepared.get(preparedKey(voice, text, true, speed)) ??
      (!aligned ? this.prepared.get(preparedKey(voice, text, false, speed)) : null);
    // Only 24 kHz voices use the prepared sentence cache.
    return entry ? entry.frames / 24_000 : null;
  }
  hasPreparedAsr(voice, text) {
    return !!this.prepared.get(preparedKey(voice, text, true, this.generationSpeed(voice)))?.asr;
  }

  bookSpeechStorage() {
    const storage = this.preparedStorage;
    const bookId = storage?.bookId();
    return bookId ? {
      read: key => storage.read(bookId, key),
      save: (key, entry, options) => storage.save(bookId, key, entry, options),
      observe: (segment, key, frames, asr) => storage.observe?.(bookId, segment, key, frames, asr),
    } : null;
  }

  finishCapture(capture, storage, segment, ranges = null) {
    if (!capture) return false;
    const captured = capture.finish();
    const entry = this.prepared.get(capture.key);
    const aligned = ranges && !entry?.asr && this.prepared.retainAsr(capture.key, entry, ranges);
    // Foreground audio should never wait on a disk write or retain a queue of
    // extra PCM for storage while the browser is busy.
    if ((captured || aligned) && storage && !this.savingPrepared) {
      const { frames, asr } = entry;
      this.savingPrepared = storage.save(capture.key, entry, { evict: captured })
        .then(saved => { if (saved) storage.observe(segment, capture.key, frames, !!asr); })
        .catch(() => {}).finally(() => { this.savingPrepared = null; });
    }
    return captured;
  }

  preload(segments, voice, onState = () => {}, createAligner = null) {
    this.cancelPreloading();
    const player = this;
    const generationSpeed = this.generationSpeed(voice);
    let client, currentSegment, aligner, readyAligner;
    const refine = createAligner && voice !== 'leokani' ? async (segment, signal, cache) => {
      const entry = cache.get(segment.key);
      if (!entry) return false;
      if (entry.asr) return true;
      try {
        const ranges = await alignPreparedSentence(segment.text, entry.chunks, () =>
          readyAligner ??= Promise.resolve().then(createAligner).then(async instance => {
            aligner = instance;
            if (!signal.aborted) await aligner.prepare?.({ signal });
            return aligner;
          }), signal);
        return !!ranges && !signal.aborted && cache.retainAsr(segment.key, entry, ranges);
      } catch {
        // Optional timing must not cancel preparation of playable PCM.
        return false;
      }
    } : null;
    const preloader = new SentencePreloader(this.prepared, async function* (segment, signal) {
      currentSegment = segment;
      const workerVoice = WORKER_VOICES.get(voice);
      const model = workerVoice ? (client ??= new workerVoice.Client({ speedPercent: generationSpeed, onProgress: progress => {
        if (signal.aborted || !currentSegment) return;
        if (progress.phase === 'loading') onState({ phase: 'loading', segment: currentSegment,
          progress: { file: workerVoice.label, ...progress } });
        else if (progress.phase === 'synthesizing') onState({ phase: 'preparing', segment: currentSegment });
      } })) : await player.loadPhonon(progress => {
        if (!signal.aborted) onState({ phase: 'loading', segment, progress });
      }, signal);
      if (signal.aborted) return;
      if (model.sampleRate !== 24_000) throw new Error('Prepared audio requires a 24 kHz voice');
      const closeOnAbort = () => { if (workerVoice) client?.close(); };
      signal.addEventListener('abort', closeOnAbort, { once: true });
      const aligned = voice === 'leokani';
      const stream = aligned ? model.streamAligned(segment.text, { signal }) : model.stream(segment.text, { signal, backpressure: true, preparation: true });
      let complete = false;
      try {
        for await (const part of stream) yield aligned ? part : { pcm: part, timing: null };
        complete = true;
      } finally {
        signal.removeEventListener('abort', closeOnAbort);
        // Preserve a normally exhausted sentence worker for the next
        // sentence. An early exit closes the worker and the next sentence
        // will need a new one.
        if (!workerVoice || !complete) stream.cancel?.();
        if (workerVoice && !complete) client = null;
      }
    }, refine, this.bookSpeechStorage());
    this.preloader = preloader;
    function* items() { for (const segment of segments) yield { ...segment, key: preparedKey(voice, segment.text, true, generationSpeed) }; }
    return preloader.start({ [Symbol.iterator]: items }, onState, 10).finally(() => {
      client?.close();
      aligner?.close();
      if (player.preloader === preloader) player.preloader = null;
    });
  }

  async play(text, onSegment = () => {}, alignment = null, voice = 'phonon', observer = {}, output = null) {
    this.cancelPreloading();
    this.stop();
    const generation = this.generation;
    const storage = this.bookSpeechStorage();
    let rate = this.rate;
    const generationSpeed = this.generationSpeed(voice);
    // Construct and resume in the user's click handler, before model loading.
    let context;
    try { context = output?.context ?? new AudioContext({ sampleRate: 24000 }); }
    catch (error) { this.report(`Playback failed: ${error.message}`); return; }
    this.context = context;
    let flushPlayed = () => {};
    try {
      this.chapterGate = typeof context.createGain === 'function' ? new ChapterGate(context,
        (checkpoint, boundary) => { flushPlayed(boundary ?? context.currentTime); this.chapterCut?.(checkpoint, null); },
        error => this.chapterCut?.(null, error)) : null;
    } catch { this.chapterGate = null; }
    const chapterGate = this.chapterGate;
    let synthesizingSegment = null;
    let synthesizingHasAudio = false;
    let destination = chapterGate?.output ?? context.destination;
    try {
      if (typeof context.createGain === 'function') {
        this.volumeGain = context.createGain();
        this.volumeGain.gain.value = this.volume;
        this.volumeGain.connect(destination);
        destination = this.volumeGain;
      } else if (this.volume !== 1) {
        throw new Error('Volume control is unavailable');
      }
    } catch (error) {
      this.stop();
      this.report(`Playback failed: ${error.message}`);
      return;
    }
    this.playedClock = new PresentedAudioClock();
    let next = null;
    let scheduledUntil = null;
    let sourceQueued = 0;
    let controller;
    let flushAlignedSegments = () => {};
    const playedSegments = [];
    const chunks = [];
    let handoffUntil = 0;
    const attachSource = (chunk, source, gain) => {
      this.sources.add(source);
      source.onended = () => {
        this.sources.delete(source);
        gain?.disconnect();
        if (chunk.source === source) {
          const index = chunks.indexOf(chunk);
          if (index >= 0) chunks.splice(index, 1);
        }
      };
    };
    const makeBuffer = (pcm, sampleRate, speed) => {
      const output = stretchTempo(pcm, sampleRate, speed);
      const buffer = context.createBuffer(1, output.length, sampleRate);
      buffer.copyToChannel(output, 0);
      return buffer;
    };
    const connectSource = (buffer, duration, speed) => {
      const source = context.createBufferSource();
      source.buffer = buffer;
      // Correct only frame rounding. Tempo is already applied to the buffer.
      if (source.playbackRate) source.playbackRate.value = buffer.duration * speed / duration;
      const gain = typeof this.volumeGain?.gain?.linearRampToValueAtTime === 'function' ? context.createGain() : null;
      if (gain) gain.connect(destination);
      source.connect(gain ?? destination);
      return { source, gain };
    };
    const queueBuffer = (pcm, sampleRate, chapter) => {
      const duration = pcm.length / sampleRate;
      const buffer = makeBuffer(pcm, sampleRate, rate);
      next = Math.max(next, context.currentTime + 0.01);
      const { source, gain } = connectSource(buffer, duration, rate);
      const chunk = { pcm, sampleRate, start: next, presentedStart: next, offset: 0, duration, rate, source, gain,
        sourceStart: sourceQueued };
      chunk.end = chunk.start + chunk.duration / rate;
      attachSource(chunk, source, gain);
      chunks.push(chunk);
      source.start(chunk.start);
      this.playedClock.at(context.currentTime);
      this.playedClock.append(chunk.start, chunk.end, rate, chapter);
      sourceQueued += duration;
      scheduledUntil = next = chunk.end;
      return chunk;
    };
    this.retime = value => {
      if (generation !== this.generation || this.context !== context || context.state === 'closed') return false;
      if (value === rate) return true;
      if (chapterGate?.check() || generation !== this.generation) return false;
      const replacements = [];
      try {
        const buffers = new Map(chunks.filter(chunk => chunk.end > context.currentTime)
          .map(chunk => [chunk, makeBuffer(chunk.pcm, chunk.sampleRate, value)]));
        if (chapterGate?.check() || generation !== this.generation) return false;
        const now = context.currentTime;
        // Leave time for browsers that send the graph changes after the
        // current UI task. The old audio continues through this interval.
        const lead = context.state === 'running' && typeof this.volumeGain?.gain?.linearRampToValueAtTime === 'function'
          ? 0.06 : 0;
        const cutover = Math.max(now + lead, handoffUntil);
        const plan = planRateChange(chunks, cutover, value);
        const map = time => time <= cutover ? time : mapRetimedTime(plan, cutover, time);
        for (const item of plan) {
          const buffer = buffers.get(item.chunk);
          const { source, gain } = connectSource(buffer, item.duration, value);
          const fade = gain && item.chunk.gain && item.chunk.start <= cutover
            ? Math.min(0.006, item.end - cutover, item.chunk.end - cutover) : 0;
          replacements.push({ item, source, gain, fade, buffer });
        }
        if (chapterGate && !chapterGate.retimeFuture(map)) throw new Error('Could not update chapter timer');
        this.playedClock.retimeFuture(now, map, cutover);
        if (next !== null) next = map(next);
        if (scheduledUntil !== null) scheduledUntil = map(scheduledUntil);
        for (const item of playedSegments) item.end = map(item.end);
        // Submit queued replacements before the active handoff so a stall
        // during that handoff cannot prevent the next sentence from starting.
        if (lead) replacements.reverse();
        handoffUntil = cutover;
        for (const { item, source, gain, fade, buffer } of replacements) {
          const chunk = item.chunk, old = chunk.source, oldGain = chunk.gain;
          const presentedStart = chunk.presentedStart <= cutover ? chunk.presentedStart : item.start;
          Object.assign(chunk, { start: item.start, presentedStart, end: item.end, offset: item.offset, rate: value, source, gain });
          attachSource(chunk, source, gain);
          if (fade > 0) {
            const fadeEnd = cutover + fade;
            handoffUntil = fadeEnd + 1 / context.sampleRate;
            gain.gain.value = 0;
            gain.gain.setValueAtTime(0, cutover);
            gain.gain.linearRampToValueAtTime(1, fadeEnd);
            // The rendering thread can advance as soon as start() is called.
            // The old source must already have its matching fade scheduled.
            oldGain.gain.setValueAtTime(1, cutover);
            oldGain.gain.linearRampToValueAtTime(0, fadeEnd);
            try { old.stop(fadeEnd); } catch {}
          } else {
            this.sources.delete(old);
            try { old.stop(); } catch {}
          }
          source.start(item.start, item.offset / item.duration * buffer.duration);
          // If a browser starts a late source at its original buffer offset,
          // it still must stop at the next chunk's scheduled boundary.
          source.stop(item.end);
        }
        rate = value;
        return true;
      } catch (error) {
        for (const { source, gain } of replacements) {
          try { source.stop(); } catch {}
          gain?.disconnect();
        }
        this.stop();
        this.report(`Playback failed: ${error.message}`);
        return false;
      }
    };
    let watchingPlayed = false;
    flushPlayed = (through = context.currentTime) => {
      while (generation === this.generation && playedSegments.length && playedSegments[0].end <= through) {
        observer.onPlayed?.(playedSegments.shift().segment);
      }
    };
    const watchPlayed = (segment, end) => {
      if (!observer.onPlayed) return;
      playedSegments.push({ segment, end });
      if (watchingPlayed) return;
      watchingPlayed = true;
      void (async () => {
        while (generation === this.generation && playedSegments.length) {
          if (chapterGate?.check()) break;
          flushPlayed();
          if (generation === this.generation && playedSegments.length) await waitForHighlightClock(context, controller.signal, 50);
        }
        watchingPlayed = false;
      })();
    };
    try {
      // Pause/resume requests issued while the initial resume is pending must
      // run after it, rather than observing a stale `suspended` state.
      this.control = output?.ready ?? context.resume();
      await this.control;
      if (generation !== this.generation) return;
      controller = new AbortController();
      this.controller = controller;
      const reportVoiceProgress = progress => {
        if (generation !== this.generation) return;
        // Prepared audio can play while the voice worker loads for later sentences.
        if (progress && scheduledUntil !== null && scheduledUntil > context.currentTime) return;
        observer.onVoiceProgress?.(progress);
        if (progress) this.report(formatVoiceProgress(progress));
      };
      let model;
      const worker = WORKER_VOICES.get(voice);
      if (worker) {
        const { Client, label: file } = worker;
        model = this.workerVoice = new Client({ speedPercent: generationSpeed, onProgress: progress => {
          if (progress.phase === 'loading') reportVoiceProgress({ file, ...progress });
          else if (progress.phase === 'synthesizing') reportVoiceProgress(null);
        } });
      } else {
        if (!this.modelPromise || this.modelLoading) reportVoiceProgress({ file: 'Phonon voice' });
        model = await this.loadPhonon(reportVoiceProgress, controller.signal);
        reportVoiceProgress(null);
      }
      if (generation !== this.generation) return;
      model = withPreparedAudio(model, this.prepared, voice, generationSpeed);
      const restorePrepared = async (segment, text, aligned) => {
        if (!storage || model.sampleRate !== 24_000 || this.hasPrepared(voice, text, aligned)) return;
        const signal = controller.signal;
        const timed = preparedKey(voice, text, true, generationSpeed);
        const untimed = preparedKey(voice, text, false, generationSpeed);
        const evictable = new Set();
        const confirmSaved = (key, frames, asr) => storage.observe(segment, key, frames, asr);
        const restored = await this.prepared.restore(timed, storage.read, signal, evictable, confirmSaved);
        if (!restored && !aligned && timed !== untimed && !signal.aborted) {
          await this.prepared.restore(untimed, storage.read, signal, evictable, confirmSaved);
        }
      };
      this.preparationStartedAt = context.currentTime;
      next = context.currentTime + 0.05;
      if (voice === 'phonon') this.report(context.state === 'suspended' ? 'Paused.' : 'Speaking…');
      const segments = typeof text === 'string' ? [text] : text;
      if (alignment) {
        let alignerPromise;
        // Callbacks for adjacent queued sentences can wake out of order when
        // timers are delayed. Once a newer sentence is presented, an older
        // callback must not restore its selection or clear its highlight.
        let presentedSegment = -1, presentedChunk = -1, queuedChunk = 0, reportedWorkerAudio = false;
        let preparedFrames = 0, allAsrAligned = false, asrRanges = null;
        let segmentSourceStart = 0;
        let capture = null;
        const current = () => generation === this.generation;
        const pendingStarts = [];
        // Browser timers can be throttled past the end of several chunks.
        // Settle the newest started chunk even when its audio has ended, so
        // reading progress follows playback without replaying stale callbacks.
        flushAlignedSegments = () => {
          let latest = null;
          while (pendingStarts.length && pendingStarts[0].chunk.presentedStart <= context.currentTime) {
            latest = pendingStarts.shift();
          }
          if (!latest || !current()) return;
          const newSegment = presentedSegment !== latest.segmentIndex;
          presentedSegment = latest.segmentIndex;
          presentedChunk = latest.chunkIndex;
          if (latest.first || newSegment) onSegment(latest.segmentIndex, latest.segment, latest.sourceStart);
          if (!current()) return;
          // Do not surface a warning for audio that has already ended.
          if (context.currentTime < latest.chunk.end) {
            if (latest.warning) alignment.onWarning(latest.warning);
            else alignment.onWarningClear?.();
          }
          if (!current()) return;
          alignment.onWord(latest.segment, null);
        };
        const getAligner = () => alignerPromise ??= Promise.resolve().then(alignment.createAligner).then(aligner => {
          if (!current()) { aligner.close(); throw new DOMException('Playback cancelled', 'AbortError'); }
          this.aligner = aligner;
          return aligner;
        });
        // Model loading is independent of this sentence's PCM. Start it while
        // the voice generates, but retain failure for the ordinary fail-closed
        // audio fallback and attach a rejection handler immediately.
        let preparePromise;
        const prepareAligner = () => preparePromise ??= getAligner().then(async aligner => {
          await aligner.prepare?.({ signal: controller.signal });
          return { aligner };
        }).catch(error => ({ error }));
        const getPreparedAligner = async () => {
          const result = await prepareAligner();
          if (result.error) throw result.error;
          return result.aligner;
        };
        const enqueue = async (segmentIndex, segment, pcm, ranges, first, warning) => {
          if (!pcm.length) return;
          while (current() && shouldWaitForQueue(context, next, pcm.length / model.sampleRate / rate, model.sampleRate, this.sources.size, rate)) {
            await waitForHighlightClock(context, controller.signal, 50);
          }
          if (!current()) return;
          const chunk = queueBuffer(pcm, model.sampleRate, segment.chapter);
          synthesizingHasAudio = true;
          if (worker && !reportedWorkerAudio) {
            reportedWorkerAudio = true;
            this.report(context.state === 'suspended' ? 'Paused.' : 'Speaking…');
          }
          const chunkIndex = queuedChunk++;
          capture?.add(pcm, voice === 'leokani' ? { ranges, warning } : null);
          preparedFrames += pcm.length;
          observer.onBuffered?.(preparedFrames / model.sampleRate);
          allAsrAligned &&= Array.isArray(ranges) && ranges.length > 0 && !warning;
          if (first && allAsrAligned) asrRanges = ranges;
          if (first && current()) observer.onQueued?.(segment);
          pendingStarts.push({ chunk, chunkIndex, segmentIndex, segment, first, warning, sourceStart: segmentSourceStart });
          void (async () => {
            while (current() && chunk.presentedStart > context.currentTime) {
              const delay = highlightDelay(chunk.presentedStart - context.currentTime);
              await waitForHighlightClock(context, controller.signal, delay);
            }
            if (current()) chapterGate?.check();
            if (current()) flushAlignedSegments();
            if (!current() || context.currentTime >= chunk.end || chunkIndex !== presentedChunk) return;
            if (!ranges) return;
            let last = null, rangeIndex = 0;
            while (current() && presentedSegment === segmentIndex && presentedChunk === chunkIndex) {
              const now = context.currentTime;
              if (now >= chunk.end) break;
              const presented = this.playedClock.sample(now);
              const sourceFrame = (presented.source - chunk.sourceStart) * model.sampleRate;
              const frame = Math.max(0, Math.round(sourceFrame));
              while (ranges[rangeIndex]?.endFrame <= frame) rangeIndex++;
              const range = ranges[rangeIndex];
              const active = range && range.startFrame <= frame ? range : null;
              if (active !== last) { alignment.onWord(segment, active); last = active; }
              const boundary = active ? active.endFrame : range?.startFrame;
              // Wake close to short word boundaries and recheck the audio clock.
              // A live speed change can still be playing at the previous rate.
              const framesPerSecond = Math.max(presented.rate, rate) * model.sampleRate;
              const seconds = range ? (boundary - sourceFrame) / framesPerSecond : chunk.end - now;
              await waitForHighlightClock(context, controller.signal, highlightDelay(seconds));
            }
            if (current() && presentedSegment === segmentIndex && presentedChunk === chunkIndex) alignment.onWord(segment, null);
          })();
        };
        await playAlignedSegments({ segments, model, signal: controller.signal,
          isCurrent: current, getAligner: getPreparedAligner, setStream: stream => { this.stream = stream; },
          beforeSegment: async segment => {
            const segmentText = typeof segment === 'string' ? segment : segment.text;
            await restorePrepared(segment, segmentText, true);
            if (!current()) return false;
            synthesizingSegment = segment;
            synthesizingHasAudio = false;
            chapterGate?.record(segment, next);
            segmentSourceStart = sourceQueued;
            preparedFrames = 0;
            allAsrAligned = voice !== 'leokani';
            asrRanges = null;
            if (voice !== 'leokani' && model.sampleRate === 24_000 && !model.asrRanges(segmentText)) void prepareAligner();
            capture = model.sampleRate === 24_000 ? new SentenceCapture(this.prepared, preparedKey(voice, segmentText, true, generationSpeed)) : null;
            if (current()) observer.onPreparing?.(segment);
            return current();
          },
          afterSegment: segment => {
            const segmentText = typeof segment === 'string' ? segment : segment.text;
            const ranges = allAsrAligned ? asrRanges : null;
            const retained = current() && (this.finishCapture(capture, storage, segment, ranges) || this.hasPrepared(voice, segmentText));
            if (retained) observer.onRetained?.(segment);
            capture = null;
            if (current()) observer.onPrepared?.(segment, {
              durationSeconds: preparedFrames / model.sampleRate, asrAligned: allAsrAligned && preparedFrames > 0,
            });
            if (current() && preparedFrames > 0) watchPlayed(segment, next);
            synthesizingSegment = null;
          },
          enqueue });
      } else {
      const iterator = segments[Symbol.iterator]();
      const pendingSegmentStarts = [];
      const notifyStartedSegments = () => {
        let latest = null;
        while (pendingSegmentStarts.length && pendingSegmentStarts[0].chunk.presentedStart <= context.currentTime) {
          latest = pendingSegmentStarts.shift();
        }
        if (latest && generation === this.generation) onSegment(latest.index, latest.segment, latest.chunk.sourceStart);
      };
      let index = 0;
      while (generation === this.generation) {
        const item = iterator.next();
        if (item.done) break;
        const segmentIndex = index++;
        const segment = item.value;
        synthesizingSegment = segment;
        synthesizingHasAudio = false;
        const segmentText = typeof segment === 'string' ? segment : segment.text;
        if (!segmentText) continue;
        // Record the preceding chapter's end before generating this chapter.
        // A slow next inference must not delay the end-of-chapter timer.
        chapterGate?.record(segment, next);
        await restorePrepared(segment, segmentText, false);
        if (generation !== this.generation) break;
        observer.onPreparing?.(segment);
        const capture = model.sampleRate === 24_000 && !this.hasPrepared(voice, segmentText, false)
          ? new SentenceCapture(this.prepared, preparedKey(voice, segmentText, false, generationSpeed)) : null;
        const stream = model.stream(segmentText, { signal: controller.signal, backpressure: true });
        this.stream = stream;
        let first = true, queuedThisSegment = false, preparedFrames = 0;
        for await (const pcm of stream) {
          if (generation !== this.generation) break;
          if (!pcm.length) continue;
          validatePcmChunk(pcm);
          while (generation === this.generation && shouldWaitForQueue(context, next, pcm.length / model.sampleRate / rate, model.sampleRate, this.sources.size, rate)) {
            await waitForHighlightClock(context, controller.signal, 50);
          }
          if (generation !== this.generation) break;
          const chunk = queueBuffer(pcm, model.sampleRate, segment.chapter);
          synthesizingHasAudio = true;
          if (first) {
            first = false;
            if (worker) this.report(context.state === 'suspended' ? 'Paused.' : 'Speaking…');
            pendingSegmentStarts.push({ index: segmentIndex, segment, chunk });
            void (async () => {
              while (generation === this.generation && chunk.presentedStart > context.currentTime) {
                await waitForHighlightClock(context, controller.signal);
              }
              // A backgrounded browser can wake several callbacks late. Report
              // the most recent started segment, rather than briefly moving
              // progress through old segments or skipping a long active one.
              if (generation === this.generation) chapterGate?.check();
              if (generation === this.generation) notifyStartedSegments();
            })();
          }
          capture?.add(pcm);
          preparedFrames += pcm.length;
          observer.onBuffered?.(preparedFrames / model.sampleRate);
          if (first === false && !queuedThisSegment) {
            queuedThisSegment = true;
            if (generation === this.generation) observer.onQueued?.(segment);
          }
        }
        if (first && generation === this.generation) throw new Error('Speech synthesis produced no audio');
        const retained = generation === this.generation && (this.finishCapture(capture, storage, segment) || this.hasPrepared(voice, segmentText, false));
        if (retained) observer.onRetained?.(segment);
        if (generation === this.generation) observer.onPrepared?.(segment, {
          durationSeconds: preparedFrames / model.sampleRate, asrAligned: false,
        });
        if (generation === this.generation && preparedFrames > 0) watchPlayed(segment, next);
        synthesizingSegment = null;
      }
      }
      if (generation !== this.generation) return;
      // Wall-clock time continues while an AudioContext is suspended; wait on
      // its audio clock so a pause cannot truncate the final scheduled buffer.
      while (generation === this.generation && next > context.currentTime) {
        await waitForHighlightClock(context, controller.signal, 50);
      }
      if (generation === this.generation && !chapterGate?.finish()) {
        flushPlayed();
        flushAlignedSegments();
        if (generation === this.generation) { this.report('Playback finished.'); this.stop(); }
      }
    } catch (error) {
      if (generation === this.generation) observer.onPreparationStopped?.();
      // Earlier PCM may already be queued when a later synthesis fails. Let
      // the audio clock drain it before surfacing the error; Stop still
      // invalidates the generation and breaks this wait.
      while (generation === this.generation && scheduledUntil !== null && context.state !== 'closed' && scheduledUntil > context.currentTime) {
        await waitForHighlightClock(context, controller.signal, 50);
      }
      // If next-chapter synthesis fails while the current chapter is still
      // draining, honor an already-reached chapter cutoff and its restart
      // checkpoint before reporting that speculative future failure.
      if (generation === this.generation && !chapterGate?.check()) {
        flushPlayed();
        flushAlignedSegments();
        if (generation === this.generation) {
          observer.onFailure?.(error, synthesizingSegment,
            !synthesizingHasAudio && context.state !== 'closed' && (scheduledUntil === null || scheduledUntil <= context.currentTime));
          this.report(`Playback failed: ${error.message}`); this.stop();
        }
      }
    }
  }

  setPaused(paused) {
    const context = this.context;
    const generation = this.generation;
    if (!context) return Promise.resolve(false);
    const operation = this.control.catch(() => {}).then(async () => {
      if (generation !== this.generation || this.context !== context || context.state === 'closed') return false;
      if (paused && context.state !== 'suspended') await context.suspend();
      if (!paused && context.state !== 'running') await context.resume();
      return generation === this.generation && this.context === context &&
        context.state === (paused ? 'suspended' : 'running');
    });
    this.control = operation;
    return operation;
  }

  pause() { return this.setPaused(true); }

  /** Arm a render-clock cutoff; callback receives the next chapter checkpoint. */
  armChapterSleep(chapter, onCut) {
    if (!this.context || !this.chapterGate) return false;
    this.chapterCut = onCut;
    return this.chapterGate.arm(chapter);
  }

  /** Apply an already-reached deadline before allowing it to be disabled. */
  disarmChapterSleep() {
    if (!this.chapterGate) return true;
    const disabled = this.chapterGate.disarm();
    if (disabled) this.chapterCut = null;
    return disabled;
  }

  checkChapterSleep() { return this.chapterGate?.check() ?? false; }

  /** Scheduled speech delivered to the audio rendering clock, excluding gaps. */
  playedSeconds() {
    return this.context && this.playedClock ? this.playedClock.at(this.context.currentTime) : null;
  }

  /** Presented source audio, expressed at 1× for remaining-time estimates. */
  playedSourceSeconds() {
    return this.context && this.playedClock ? this.playedClock.sourceAt(this.context.currentTime) : null;
  }

  playedChapterSeconds(chapter) {
    return this.context && this.playedClock ? this.playedClock.chapterAt(this.context.currentTime, chapter) : null;
  }

  isWaitingForAudio() {
    if (this.context?.state !== 'running' || this.preparationStartedAt === undefined) return false;
    const submittedEnd = this.playedClock.lastEnd;
    const waitFrom = submittedEnd || this.preparationStartedAt;
    const delay = submittedEnd ? BUFFER_DRAIN_WAIT_SECONDS : FIRST_AUDIO_WAIT_SECONDS;
    return this.context.currentTime - waitFrom >= delay;
  }

  resume() { return this.setPaused(false); }

  setRate(value) {
    if (!Number.isFinite(value) || value < 0.5 || value > 2) return false;
    if (this.retime && !this.retime(value)) return false;
    this.rate = value;
    return true;
  }

  // A new generation speed changes synthesized speech. End any old session
  // and preparation before accepting it, and discard the old audio cache.
  generationSpeed(voice) {
    return this.generationSpeeds.get(voice) ?? defaultGenerationSpeed(voice);
  }

  setGenerationSpeed(percent, voice = 'sky') {
    if (!supportsGenerationSpeed(voice) || !GENERATION_SPEED_PRESETS.includes(percent)) return false;
    if (this.generationSpeed(voice) === percent) return true;
    this.stop();
    this.clearPrepared();
    this.generationSpeeds.set(voice, percent);
    return true;
  }

  setVolume(value) {
    if (!Number.isFinite(value) || value < 0 || value > 1) return false;
    if (this.context && !this.volumeGain && value !== 1) {
      this.stop();
      this.report('Playback failed: Volume control is unavailable.');
      return false;
    }
    this.volume = value;
    if (this.volumeGain) this.volumeGain.gain.value = value;
    return true;
  }

  isRunning() { return this.context?.state === 'running'; }

  stop() {
    this.cancelPreloading();
    this.generation++;
    this.controller?.abort();
    this.workerVoice?.close();
    this.workerVoice = undefined;
    this.stream?.cancel();
    this.aligner?.close();
    this.chapterGate?.close();
    this.chapterGate = null;
    try { this.volumeGain?.disconnect(); } catch {}
    this.volumeGain = null;
    this.chapterCut = null;
    this.aligner = undefined;
    this.controller = undefined;
    this.stream = undefined;
    this.retime = undefined;
    for (const source of this.sources) { try { source.stop(); } catch {} }
    this.sources.clear();
    const context = this.context;
    this.context = undefined;
    this.playedClock = undefined;
    this.preparationStartedAt = undefined;
    this.control = Promise.resolve();
    if (context && context.state !== 'closed') void context.close().catch(() => {});
  }
}
