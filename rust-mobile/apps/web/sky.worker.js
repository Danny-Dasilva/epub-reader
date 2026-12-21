import { phonemizeInflectText, phonemesToTokenIds, splitInflectText, boundaryPauseSeconds } from './sky-frontend.js';
import { inferSkyChunk } from './sky-inference.js';
import { defaultGenerationSpeed, GENERATION_SPEED_PRESETS } from './generation-speed.js';

const assets = new URL('./vendor/sky/', import.meta.url);
let instance;
async function load(progress) {
  progress({ phase: 'loading', file: 'Sky metadata', loaded: 0, total: 3 });
  const [ort, configResponse, symbolsResponse] = await Promise.all([
    import(new URL('ort.wasm.bundle.min.mjs', assets)), fetch(new URL('config.json', assets)), fetch(new URL('symbols.json', assets)),
  ]);
  if (!configResponse.ok || !symbolsResponse.ok) throw new Error('Sky assets are missing; run the staging script');
  const [config, inventory] = await Promise.all([configResponse.json(), symbolsResponse.json()]);
  if (config?.data?.sampling_rate !== 24_000 || !Array.isArray(inventory?.symbols) || inventory.count !== inventory.symbols.length) {
    throw new Error('Sky assets are incompatible');
  }
  ort.env.wasm.numThreads = 1;
  ort.env.wasm.wasmPaths = assets.href;
  progress({ phase: 'loading', file: 'Sky duration model', loaded: 1, total: 3 });
  const durationSession = await ort.InferenceSession.create(new URL('duration.onnx', assets).href, { executionProviders: ['wasm'] });
  try {
    progress({ phase: 'loading', file: 'Sky decoder', loaded: 2, total: 3 });
    const decoderSession = await ort.InferenceSession.create(new URL('decode.onnx', assets).href, { executionProviders: ['wasm'] });
    return { ort, config, inventory, durationSession, decoderSession };
  } catch (error) { await durationSession.release(); throw error; }
}

async function* synthesize(text, speedPercent, progress = () => {}) {
  if (typeof text !== 'string' || text.length > 65_536) throw new Error('Sentence is too long for Sky');
  if (!GENERATION_SPEED_PRESETS.includes(speedPercent)) throw new Error('Invalid Sky generation speed');
  const chunks = splitInflectText(text);
  if (!chunks.length || chunks.length > 64) throw new Error('Sentence exceeds the Sky chunk limit');
  const engine = await (instance ??= load(progress));
  progress({ phase: 'synthesizing' });
  for (let index = 0; index < chunks.length; index++) {
    const phonemes = await phonemizeInflectText(chunks[index], engine.config.deployment_frontend?.language ?? 'en-us');
    const tokens = phonemesToTokenIds(phonemes, engine.inventory, engine.config.data.add_blank);
    const pcm = await inferSkyChunk({ ...engine, tokens, speed: speedPercent / 100, seed: index });
    const pause = index ? Math.round(24_000 * boundaryPauseSeconds(chunks[index - 1])) : 0;
    if (pause + pcm.length > 24_000 * 20) throw new Error('Sky chunk exceeds 20 seconds');
    if (!pause) yield pcm;
    else { const padded = new Float32Array(pause + pcm.length); padded.set(pcm, pause); yield padded; }
  }
}

const streams = new Map();
self.onmessage = async ({ data }) => {
  try {
    if (data.stream !== true && data.next !== true) throw new Error('Sky requires streaming requests');
    let request = streams.get(data.id);
    if (data.stream === true) {
      if (request) throw new Error('Duplicate Sky stream');
      // An already-open v98 client can encounter this worker after a shell
      // update. Its requests had no speed field and used the 1.05× default.
      const speedPercent = data.speedPercent === undefined ? defaultGenerationSpeed('sky') : data.speedPercent;
      const stream = synthesize(data.text, speedPercent, data.progress === true ? progress => self.postMessage({ id: data.id, progress }) : undefined);
      request = { stream, speedPercent };
      streams.set(data.id, request);
    }
    if (!request) throw new Error('Unknown Sky stream');
    const part = await request.stream.next();
    if (part.done) { streams.delete(data.id); self.postMessage({ id: data.id, done: true, speedPercent: request.speedPercent }); }
    else self.postMessage({ id: data.id, pcm: part.value, timing: null, speedPercent: request.speedPercent }, [part.value.buffer]);
  } catch (error) {
    streams.delete(data.id);
    self.postMessage({ id: data.id, error: `Sky voice unavailable: ${error?.message ?? error}. Check the staged assets and try again.` });
  }
};
