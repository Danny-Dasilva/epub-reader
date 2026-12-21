// Fixed-text reference using the web worker's split, per-chunk seed and pause.
import * as ort from 'onnxruntime-web';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { phonemizeInflectText, splitInflectText, boundaryPauseSeconds, applyEdgeFade } from '../../../src/lib/tts/inflectFrontend.ts';

const [output, text] = process.argv.slice(2);
if (!output || text === undefined || process.argv.length !== 4) throw new Error('usage: node web-chunk-reference.mjs PCM_OUTPUT TEXT');
const root = resolve('public/models/inflect/sky-v3');
const config = JSON.parse(readFileSync(`${root}/config.json`, 'utf8'));
const inventory = JSON.parse(readFileSync(`${root}/symbols.json`, 'utf8'));
if (inventory.count !== inventory.symbols.length) throw new Error('invalid inventory');
ort.env.wasm.numThreads = 1;
ort.env.wasm.wasmPaths = pathToFileURL(resolve('node_modules/onnxruntime-web/dist')).href + '/';
const options = { executionProviders: ['wasm'], graphOptimizationLevel: 'all' };
const duration = await ort.InferenceSession.create(`${root}/onnx/duration.onnx`, options);
const decoder = await ort.InferenceSession.create(`${root}/onnx/decode.onnx`, options);
const chunks = splitInflectText(text);
const speedPercent = Number(process.env.SKY_PROBE_SPEED_PERCENT ?? '100');
if (!Number.isInteger(speedPercent) || speedPercent < 50 || speedPercent > 200) throw new Error('invalid probe speed');
const parts = [];
for (let chunk = 0; chunk < chunks.length; chunk++) {
  const phonemes = await phonemizeInflectText(chunks[chunk]);
  let ids = [...phonemes].map(symbol => {
    const index = inventory.symbols.indexOf(symbol);
    if (index < 0) throw new Error(`unknown fixture phoneme: ${symbol}`);
    return index;
  });
  if (config.data.add_blank) ids = [...ids.flatMap(id => [0, id]), 0];
  const values = await duration.run({
    tokens: new ort.Tensor('int64', BigInt64Array.from(ids, BigInt), [1, ids.length]),
    lengths: new ort.Tensor('int64', BigInt64Array.of(BigInt(ids.length)), [1]),
    length_scale: new ort.Tensor('float32', Float32Array.of(1 / Math.max(0.5, Math.min(2, speedPercent / 100))), []),
  });
  let state = chunk || 0x6d2b79f5;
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
  applyEdgeFade(pcm, config.data.sampling_rate);
  if (chunk > 0) parts.push(new Float32Array(Math.round(config.data.sampling_rate * boundaryPauseSeconds(chunks[chunk - 1]))));
  parts.push(pcm);
  console.log(`chunk=${chunk} text=${JSON.stringify(chunks[chunk])} phonemes=${JSON.stringify(phonemes)} tokens=${ids.length} frames=${values.y_mask.dims[2]} samples=${pcm.length}`);
}
const total = parts.reduce((sum, part) => sum + part.length, 0);
const bytes = Buffer.alloc(total * 4);
let offset = 0;
for (const part of parts) for (const sample of part) { bytes.writeFloatLE(sample, offset); offset += 4; }
writeFileSync(output, bytes, { flag: 'wx' });
console.log(`chunks=${chunks.length} rate=${config.data.sampling_rate} samples=${total}`);
await duration.release();
await decoder.release();
