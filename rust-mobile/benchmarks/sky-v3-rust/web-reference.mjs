// Standalone web-runtime reference for the fixed pre-phonemized Sky fixture.
// Writes little-endian float PCM only to a caller-supplied, new file.
import * as ort from 'onnxruntime-web';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { phonemizeInflectText } from '../../../src/lib/tts/inflectFrontend.ts';

const output = process.argv[2];
if (!output || process.argv.length < 3 || process.argv.length > 4) throw new Error('usage: node web-reference.mjs PCM_OUTPUT [TEXT]');
const root = resolve('public/models/inflect/sky-v3');
const config = JSON.parse(readFileSync(`${root}/config.json`, 'utf8'));
const inventory = JSON.parse(readFileSync(`${root}/symbols.json`, 'utf8'));
if (inventory.count !== inventory.symbols.length) throw new Error('invalid inventory');
const phonemes = process.argv[3] === undefined ? 'həloʊ' : await phonemizeInflectText(process.argv[3]);
let ids = [...phonemes].map(symbol => {
  const index = inventory.symbols.indexOf(symbol);
  if (index < 0) throw new Error('unknown fixture phoneme');
  return index;
});
if (config.data.add_blank) ids = [...ids.flatMap(id => [0, id]), 0];
ort.env.wasm.numThreads = 1;
ort.env.wasm.wasmPaths = pathToFileURL(resolve('node_modules/onnxruntime-web/dist')).href + '/';
const options = { executionProviders: ['wasm'], graphOptimizationLevel: 'all' };
const duration = await ort.InferenceSession.create(`${root}/onnx/duration.onnx`, options);
const decoder = await ort.InferenceSession.create(`${root}/onnx/decode.onnx`, options);
const values = await duration.run({
  tokens: new ort.Tensor('int64', BigInt64Array.from(ids, BigInt), [1, ids.length]),
  lengths: new ort.Tensor('int64', BigInt64Array.of(BigInt(ids.length)), [1]),
  length_scale: new ort.Tensor('float32', Float32Array.of(1), []),
});
let state = 0x6d2b79f5;
function random() {
  state = (state + 0x6d2b79f5) | 0;
  let value = Math.imul(state ^ (state >>> 15), 1 | state);
  value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
  return ((value ^ (value >>> 14)) >>> 0) / 4_294_967_296;
}
const count = values.m_p_exp.dims.reduce((product, value) => product * value, 1);
const noise = new Float32Array(count);
for (let i = 0; i < count; i += 2) {
  const first = Math.max(Number.EPSILON, random()), second = random();
  const magnitude = Math.sqrt(-2 * Math.log(first));
  noise[i] = magnitude * Math.cos(2 * Math.PI * second);
  if (i + 1 < count) noise[i + 1] = magnitude * Math.sin(2 * Math.PI * second);
}
const decoded = await decoder.run({
  m_p_exp: values.m_p_exp, logs_p_exp: values.logs_p_exp, y_mask: values.y_mask,
  zp_noise: new ort.Tensor('float32', noise, values.m_p_exp.dims),
  noise_scale: new ort.Tensor('float32', Float32Array.of(0.667), []),
});
const pcm = new Float32Array(decoded.waveform.data);
for (let i = 0; i < pcm.length; i++) pcm[i] = Math.max(-1, Math.min(1, pcm[i]));
const frames = Math.min(Math.round(config.data.sampling_rate * 0.005), Math.floor(pcm.length / 2));
for (let i = 0; i < frames; i++) {
  const gain = frames === 1 ? 1 : i / (frames - 1);
  pcm[i] *= gain;
  pcm[pcm.length - i - 1] *= gain;
}
const bytes = Buffer.alloc(pcm.length * 4);
for (let i = 0; i < pcm.length; i++) bytes.writeFloatLE(pcm[i], i * 4);
writeFileSync(output, bytes, { flag: 'wx' });
console.log(`phonemes=${JSON.stringify(phonemes)} tokens=${ids.length} frames=${values.y_mask.dims[2]} samples=${pcm.length} rate=${config.data.sampling_rate}`);
await duration.release();
await decoder.release();
