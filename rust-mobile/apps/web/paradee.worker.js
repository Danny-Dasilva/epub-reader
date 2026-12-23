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
    return { core, ort, voice, g2p, inferred: new Map(), fallbackIds, fallbackTokens: data.vocab.out,
      fallbackWords: data.lexicon['en-us'].w, vocab: config.vocab, dictionaries: [gold, silver] };
  } catch (error) {
    await g2p.release();
    throw error;
  }
}

const lookup = (dictionary, key) => Object.hasOwn(dictionary, key) ? dictionary[key] : undefined;
const MAX_FALLBACK_CHARS = 60;
const MAX_INFERRED_WORDS = 4096;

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

// Mirrors `english_token` in reader-tts. An apostrophe at either edge may belong
// to the word ("'tis", "o'") or be a quotation mark, so prefer the longest
// spelling the dictionaries know.
async function pronounce(engine, token) {
  const open = token.replace(/^'+/, '');
  const word = open.replace(/'+$/, '');
  for (const spelling of [token, token.replace(/'+$/, ''), open, word]) {
    const known = spelling && knownWord(engine, spelling);
    if (known) return known;
  }
  const letters = [...word];
  let result = '';
  for (let at = 0; at < letters.length; at += MAX_FALLBACK_CHARS) {
    result += await inferWord(engine, letters.slice(at, at + MAX_FALLBACK_CHARS).join(''));
  }
  return result;
}

function knownWord(engine, word) {
  const lower = word.toLowerCase();
  if (lower === 'a') return 'ɐ';
  if (lower === 'an') return 'ɐn';
  if (lower === 'the') return 'ðə';
  for (const dictionary of engine.dictionaries) {
    const entry = lookup(dictionary, word) ?? lookup(dictionary, lower);
    const pronunciation = typeof entry === 'string' ? entry : entry?.DEFAULT;
    if (pronunciation) return pronunciation;
  }
}

async function inferWord(engine, word) {
  const lower = word.toLowerCase();
  const fallback = lookup(engine.fallbackWords, word) ?? lookup(engine.fallbackWords, lower);
  if (fallback !== undefined) return fallback;
  const inferred = engine.inferred.get(lower);
  if (inferred !== undefined) return inferred;
  const unknown = engine.fallbackIds.get('<unk>');
  const ids = ['<en-us>', '#', '<s1>', ...lower, '<s2>', '#'].map(character => {
    const id = engine.fallbackIds.get(character) ?? unknown;
    if (id === undefined) throw new Error('Incompatible English G2P vocabulary');
    return id;
  });
  const dims = [1, ids.length];
  const { ort, g2p } = engine;
  // Letters from another script can yield nothing; the rest of the sentence is
  // still worth reading.
  const spoken = await runModel(g2p, {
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
    return result;
  });
  if (engine.inferred.size >= MAX_INFERRED_WORDS) engine.inferred.clear();
  engine.inferred.set(lower, spoken);
  return spoken;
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
    // Normalization has already turned spoken symbols into words; anything
    // else outside the vocabulary has no sound.
    if (!' ()'.includes(character) && lookup(engine.vocab, character) !== undefined) result += character;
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
    // Brackets and lone quotes are pieces without any sound.
    if (!ids.length) { phonemes = next; continue; }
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
  let spoken = false;
  for await (const { ids, trailing } of tokenChunks(engine, normalized)) {
    spoken = true;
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
  // Text no voice can pronounce reads as a short pause, not an error.
  if (!spoken) yield new Float32Array(SAMPLE_RATE / 4);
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
