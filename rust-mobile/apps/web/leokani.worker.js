import { decodeSpectrum } from './leokani-decoder.js';
import { leokaniWordTimings } from './leokani-timing.js';
import { planLeokaniChunks } from './leokani-chunks.js';
import { defaultGenerationSpeed, GENERATION_SPEED_PRESETS } from './generation-speed.js';

const assets = new URL('./vendor/leokani/', import.meta.url);
const MAX_RESPONSE_CHUNKS = 16;
const MAX_RESPONSE_FRAMES = 60 * 24_000;
let instance;
let terminalTiming;

function loadTerminalTiming() {
  return terminalTiming ??= import('./pkg/reader_web.js').then(async core => {
    await core.default();
    return core.terminal_highlight_end;
  }).catch(() => null);
}

async function loadFrontend() {
  // Older offline installations may only have a previous URL cached.
  for (let version = 16; version >= 2; version--) {
    try { return await import(new URL(`frontend.mjs?v=${version}`, assets)); }
    catch { /* Try the previous cached asset. */ }
  }
  return import(new URL('frontend.mjs', assets));
}

async function load(progress) {
  progress({ phase: 'loading', file: 'Leokani metadata', loaded: 0, total: 3 });
  const [{ default: createEspeak }, { createFrontend }, ort, response] = await Promise.all([
    import(new URL('espeak-probe.mjs', assets)),
    loadFrontend(),
    import(new URL('ort.wasm.bundle.min.mjs', assets)),
    fetch(new URL('config.json', assets)),
  ]);
  if (!response.ok) throw new Error('Leokani assets are missing; run the staging script');
  const config = await response.json();
  if (config.sample_rate !== 24000 || !config.vocab || typeof Intl.Segmenter !== 'function') {
    throw new Error('Leokani assets or browser are incompatible');
  }
  progress({ phase: 'loading', file: 'Leokani pronunciation', loaded: 1, total: 3 });
  const frontend = createFrontend(await createEspeak());
  ort.env.wasm.numThreads = 1;
  ort.env.wasm.wasmPaths = assets.href;
  progress({ phase: 'loading', file: 'Leokani speech model', loaded: 2, total: 3 });
  const model = await ort.InferenceSession.create(new URL('leokani-aligned.onnx', assets).href, { executionProviders: ['wasm'] });
  return { frontend, ort, model, vocab: config.vocab, segmenter: new Intl.Segmenter('en', { granularity: 'grapheme' }) };
}

async function* synthesizeChunks(text, aligned, speedPercent, progress = () => {}) {
  if (typeof text !== 'string' || text.length > 65536) throw new Error('Sentence is too long for Leokani');
  if (!GENERATION_SPEED_PRESETS.includes(speedPercent)) throw new Error('Invalid Leokani generation speed');
  const terminal = aligned ? loadTerminalTiming() : null;
  const { frontend, ort, model, vocab, segmenter } = await (instance ??= load(progress));
  progress({ phase: 'synthesizing' });
  const { phonemes, provenance, provenanceComplete } = frontend(text, { recoverPartial: aligned });
  const plan = planLeokaniChunks(text, phonemes, vocab, provenance, provenanceComplete, 400);
  // Preserve the existing partial mapping behavior for a single request.
  let canMap = plan.chunks.length === 1 || plan.mapped;
  const pending = plan.chunks.map(chunk => ({ ...chunk, limit: 400 })).reverse();
  while (pending.length) {
  const chunk = pending.pop();
  const chunkPhonemes = phonemes.slice(chunk.start, chunk.end);
  const ids = [0n];
  for (const { segment } of segmenter.segment(chunkPhonemes)) ids.push(BigInt(vocab[segment]));
  ids.push(0n);
  const output = await model.run({ ids: new ort.Tensor('int64', BigInt64Array.from(ids), [1, ids.length]), speed: new ort.Tensor('float32', Float32Array.of(speedPercent / 100), [1]) });
  const [magnitude, phase] = model.outputNames.map(name => output[name]);
  const frames = magnitude?.dims?.[2];
  if (magnitude?.dims?.length !== 3 || magnitude.dims[0] !== 1 || magnitude.dims[1] !== 513 ||
      phase?.dims?.join(',') !== magnitude.dims.join(',') || !Number.isSafeInteger(frames) || frames < 1) {
    throw new Error('Leokani returned unsupported audio dimensions');
  }
  // Retry only this not-yet-delivered chunk: replaying the whole sentence
  // after earlier chunks were sent would duplicate audible speech.
  if (frames > 1600) {
    if (chunk.limit <= 50) throw new Error('Leokani phrase exceeds the per-chunk audio limit');
    const limit = Math.floor(chunk.limit / 2);
    const protectedWords = plan.mapped ? provenance.filter(word => word.phonemes[0] >= chunk.startByte && word.phonemes[1] <= chunk.endByte)
      .map(word => ({ source: word.source, phonemes: word.phonemes.map(offset => offset - chunk.startByte) })) : null;
    const split = planLeokaniChunks(text, chunkPhonemes, vocab, null, false, limit, protectedWords);
    if (!plan.mapped && split.chunks.length > 1) canMap = false;
    const replacement = split.chunks.map(part => ({ start: chunk.start + part.start, end: chunk.start + part.end,
      startByte: chunk.startByte + part.startByte, endByte: chunk.startByte + part.endByte, limit }));
    pending.push(...replacement.reverse());
    continue;
  }
  const duration = output['/Mul_18_output_0']?.data;
  if (!duration || duration.length !== ids.length || Array.from(duration).some(x => x < 0n) ||
      Array.from(duration).reduce((sum, x) => sum + x, 0n) !== BigInt(frames)) {
    throw new Error('Leokani returned invalid token durations');
  }
  const pcm = decodeSpectrum(magnitude.data, phase.data, frames);
  let timing = null;
  if (aligned && canMap) {
    const chunkWords = chunk.startByte === 0 && chunk.end === phonemes.length ? provenance : provenance.filter(word => word.phonemes[0] >= chunk.startByte && word.phonemes[1] <= chunk.endByte)
      .map(word => ({ source: word.source, phonemes: word.phonemes.map(offset => offset - chunk.startByte) }));
    timing = leokaniWordTimings(text, chunkPhonemes, chunkWords, provenanceComplete, duration, frames);
    if (!pending.length && !timing.warning && timing.ranges?.length) {
      const adjust = await terminal;
      const last = timing.ranges.at(-1);
      if (adjust) last.endFrame = adjust(pcm, last.startFrame, last.endFrame, 24_000);
    }
  } else if (aligned) {
    timing = { ranges: null, warning: 'Word highlighting unavailable for this sentence.' };
  }
  yield { pcm, timing };
  }
}

const streams = new Map();
self.onmessage = async ({ data }) => {
  try {
    const speedPercent = data.speedPercent === undefined ? defaultGenerationSpeed('leokani') : data.speedPercent;
    const progress = data.progress === true ? progress => self.postMessage({ id: data.id, progress }) : undefined;
    if (data.stream === true || data.next === true) {
      let request = streams.get(data.id);
      if (data.stream === true) {
        if (request) throw new Error('Duplicate Leokani stream');
        request = { stream: synthesizeChunks(data.text, data.aligned === true, speedPercent, progress), speedPercent };
        streams.set(data.id, request);
      }
      if (!request) throw new Error('Unknown Leokani stream');
      const part = await request.stream.next();
      if (part.done) { streams.delete(data.id); self.postMessage({ id: data.id, done: true, speedPercent: request.speedPercent }); }
      else self.postMessage({ id: data.id, ...part.value, speedPercent: request.speedPercent }, [part.value.pcm.buffer]);
      return;
    }
    // Retain the single-response API for diagnostics. Playback uses the
    // backpressured stream above and never retains all sentence PCM here.
    const audioParts = [], ranges = [];
    let sampleOffset = 0, warning = null;
    for await (const { pcm, timing } of synthesizeChunks(data.text, data.aligned === true, speedPercent, progress)) {
      if (audioParts.length >= MAX_RESPONSE_CHUNKS) throw new Error('Sentence exceeds the Leokani chunk limit');
      if (sampleOffset + pcm.length > MAX_RESPONSE_FRAMES) throw new Error('Sentence exceeds Leokani’s 60-second audio limit');
      audioParts.push(pcm);
      for (const range of timing?.ranges ?? []) ranges.push({ ...range, startFrame: range.startFrame + sampleOffset, endFrame: range.endFrame + sampleOffset });
      sampleOffset += pcm.length;
      warning ||= timing?.warning;
    }
    const pcm = new Float32Array(sampleOffset);
    let offset = 0;
    for (const part of audioParts) { pcm.set(part, offset); offset += part.length; }
    const timing = data.aligned === true ? { ranges: ranges.length ? ranges : null, warning: warning || (ranges.length ? null : 'Word highlighting unavailable for this sentence.') } : null;
    self.postMessage({ id: data.id, pcm, timing, speedPercent }, [pcm.buffer]);
  } catch (error) {
    streams.delete(data.id);
    const message = error?.message ?? String(error);
    self.postMessage({ id: data.id, error: message === 'no pronounceable text' ? message :
      `Leokani voice unavailable: ${message}. Check the staged assets and try again.` });
  }
};
