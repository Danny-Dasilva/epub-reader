import { GENERATION_SPEED_PRESETS } from './generation-speed.js';

const assets = new URL('./vendor/paradee-8m-v1.3/', import.meta.url);
const runtime = new URL('./vendor/sky/', import.meta.url);
const SAMPLE_RATE = 24_000;
const MAX_PHONEMES = 510;
let enginePromise;

async function asset(name) {
  const response = await fetch(new URL(name, assets));
  if (!response.ok) throw new Error(`Paradee asset missing: ${name}`);
  return response;
}

async function load(report) {
  report({ phase: 'loading', file: 'Paradee pronunciation', loaded: 0, total: 3 });
  const [ort, core, config, gold, silver, compressed] = await Promise.all([
    import(new URL('ort.wasm.bundle.min.mjs', runtime)),
    import('./pkg/reader_web.js'),
    asset('config.json').then(response => response.json()),
    asset('us_gold.json').then(response => response.json()),
    asset('us_silver.json').then(response => response.json()),
    asset('g2p.json.gz.bin'),
  ]);
  if (config.model_type !== 'paradee' || config.version !== '1.3' ||
      config.sample_rate !== SAMPLE_RATE || config.voices?.[0] !== 'af_heart' || !config.vocab) {
    throw new Error('Incompatible Paradee model configuration');
  }
  const data = await new Response(compressed.body.pipeThrough(new DecompressionStream('gzip'))).json();
  await core.default();
  ort.env.wasm.numThreads = 1;
  ort.env.wasm.wasmPaths = runtime.href;
  const options = { executionProviders: ['wasm'] };
  report({ phase: 'loading', file: 'Paradee G2P', loaded: 1, total: 3 });
  const g2p = await ort.InferenceSession.create(new URL('g2p.onnx', assets).href, options);
  try {
    report({ phase: 'loading', file: 'Paradee voice', loaded: 2, total: 3 });
    const voice = await ort.InferenceSession.create(new URL('paradee_int8.onnx', assets).href, options);
    const fallbackIds = new Map(data.vocab.in.map((name, i) => [name, BigInt(i)]));
    return { core, ort, voice, g2p, fallbackIds, fallbackTokens: data.vocab.out,
      fallbackWords: data.lexicon['en-us'].w, vocab: config.vocab, dictionaries: [gold, silver] };
  } catch (error) {
    await g2p.release();
    throw error;
  }
}

const lookup = (dictionary, key) => Object.hasOwn(dictionary, key) ? dictionary[key] : undefined;

async function runModel(session, inputs, read) {
  let outputs;
  try {
    outputs = await session.run(inputs);
    return read(outputs);
  } finally {
    for (const tensor of Object.values(inputs)) tensor.dispose();
    if (outputs) for (const tensor of Object.values(outputs)) tensor.dispose();
  }
}

async function pronounce(engine, word) {
  const lower = word.toLowerCase();
  if (lower === 'a') return 'ɐ';
  if (lower === 'an') return 'ɐn';
  if (lower === 'the') return 'ðə';
  for (const dictionary of engine.dictionaries) {
    const entry = lookup(dictionary, word) ?? lookup(dictionary, lower);
    const pronunciation = typeof entry === 'string' ? entry : entry?.DEFAULT;
    if (pronunciation) return pronunciation;
  }
  const fallback = lookup(engine.fallbackWords, word) ?? lookup(engine.fallbackWords, lower);
  if (fallback !== undefined) return fallback;
  const characters = [...lower];
  if (characters.length > 60) throw new Error('English fallback word exceeds 60 characters');
  const ids = ['<en-us>', '#', '<s1>', ...characters, '<s2>', '#'].map(character => {
    const id = engine.fallbackIds.get(character);
    if (id === undefined) throw new Error(`Unsupported English G2P character ${JSON.stringify(character)}`);
    return id;
  });
  const dims = [1, ids.length];
  const { ort, g2p } = engine;
  return runModel(g2p, {
    chars: new ort.Tensor('int64', BigInt64Array.from(ids), dims),
    pad: new ort.Tensor('bool', new Uint8Array(ids.length), dims),
  }, outputs => {
    const output = outputs[g2p.outputNames[0]].data;
    let previous = 0n, result = '';
    for (let i = 0; i < Math.min(output.length, ids.length * 3); i++) {
      const token = output[i];
      if (token !== 0n && token !== previous) {
        const phoneme = engine.fallbackTokens[Number(token)];
        if (typeof phoneme !== 'string') throw new Error('Invalid English G2P output');
        result += phoneme;
      }
      previous = token;
    }
    if (!result) throw new Error('English G2P returned no phonemes');
    return result;
  });
}

async function phonemize(engine, piece) {
  let word = '', result = '';
  for (const character of piece + ' ') {
    if (/\p{Alphabetic}/u.test(character) || character === "'") {
      word += character;
      continue;
    }
    if (word) {
      result += await pronounce(engine, word);
      word = '';
    }
    if (' ()[]'.includes(character)) continue;
    const token = '“”‘’'.includes(character) ? '"' : character;
    if (lookup(engine.vocab, token) === undefined) throw new Error(`Unsupported Paradee text character ${JSON.stringify(character)}`);
    result += token;
  }
  return result;
}

async function* tokenChunks(engine, text) {
  const pieces = text.split(/\p{White_Space}+/u).filter(Boolean);
  let current = [];
  let phonemes = await phonemize(engine, pieces[0]);
  for (let index = 0; index < pieces.length; index++) {
    const next = index + 1 < pieces.length ? await phonemize(engine, pieces[index + 1]) : '';
    if (pieces[index].toLowerCase() === 'the' && /^[ˈˌ]*[AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻ]/u.test(next)) phonemes = 'ði';
    const ids = [...phonemes].map(symbol => {
      const id = lookup(engine.vocab, symbol);
      if (!Number.isSafeInteger(id)) throw new Error(`Unsupported Paradee phoneme ${JSON.stringify(symbol)}`);
      return BigInt(id);
    });
    const space = current.length > 0 ? 1 : 0;
    if (ids.length + space > MAX_PHONEMES) throw new Error('Word exceeds Paradee token limit');
    if (current.length + ids.length + space > MAX_PHONEMES) {
      yield { ids: [0n, ...current, 0n], trailing: 55 };
      current = [];
    }
    if (current.length) current.push(BigInt(engine.vocab[' ']));
    current.push(...ids);
    phonemes = next;
  }
  if (current.length) yield { ids: [0n, ...current, 0n], trailing: 180 };
}

function compactEdges(samples, trailing) {
  const first = samples.findIndex(sample => Math.abs(sample) >= 0.0005);
  if (first < 0) return samples.slice();
  let last = samples.length - 1;
  while (Math.abs(samples[last]) < 0.0005) last--;
  // Copy only the returned view so transferring the buffer excludes trimmed samples.
  return samples.slice(Math.max(0, first - 80 * 24), Math.min(samples.length, last + 1 + trailing * 24));
}

async function* synthesize(text, speedPercent, report) {
  if (typeof text !== 'string' || text.length > 65_536) throw new Error('Sentence is too long for Paradee');
  if (!GENERATION_SPEED_PRESETS.includes(speedPercent)) throw new Error('Invalid Paradee generation speed');
  const engine = await (enginePromise ??= load(report).catch(error => { enginePromise = null; throw error; }));
  report({ phase: 'synthesizing' });
  const normalized = engine.core.paradee_normalized_text(text);
  if (!normalized) { yield new Float32Array(SAMPLE_RATE / 20); return; }
  const { ort, voice } = engine;
  for await (const { ids, trailing } of tokenChunks(engine, normalized)) {
    yield await runModel(voice, {
      input_ids: new ort.Tensor('int64', BigInt64Array.from(ids), [1, ids.length]),
      speed: new ort.Tensor('float32', Float32Array.of(speedPercent / 100), [1]),
      voice: new ort.Tensor('int64', BigInt64Array.of(0n), [1]),
    }, ({ waveform }) => {
      const pcm = waveform?.data;
      if (waveform?.dims?.length !== 2 || waveform.dims[0] !== 1 ||
          !(pcm instanceof Float32Array) || !pcm.length || pcm.length > 10_000_000 ||
          pcm.some(value => !Number.isFinite(value))) throw new Error('Invalid Paradee waveform');
      return compactEdges(pcm, trailing);
    });
  }
}

const streams = new Map();
self.onmessage = async ({ data }) => {
  const { id, speedPercent } = data;
  try {
    if (data.stream === true) {
      if (streams.has(id)) throw new Error('Duplicate Paradee stream');
      const report = progress => { if (data.progress === true) self.postMessage({ id, progress }); };
      streams.set(id, { stream: synthesize(data.text, speedPercent, report), speedPercent });
    } else if (data.next !== true) throw new Error('Paradee requires streaming requests');
    const request = streams.get(id);
    if (!request) throw new Error('Unknown Paradee stream');
    const part = await request.stream.next();
    if (part.done) {
      streams.delete(id);
      self.postMessage({ id, done: true, speedPercent: request.speedPercent });
    } else {
      self.postMessage({ id, pcm: part.value, timing: null, speedPercent: request.speedPercent }, [part.value.buffer]);
    }
  } catch (error) {
    streams.delete(id);
    const reason = error?.message ?? error;
    self.postMessage({ id, error: `Paradee voice unavailable: ${reason}` });
  }
};
