// Sky v3 ONNX inference primitives. This module is not connected to the
// reader yet. The noise generator matches the original Inflect worker.
const NOISE_SCALE = 0.667;
const MAX_OUTPUT_SAMPLES = 24_000 * 20;
const MAX_NOISE_VALUES = 192 * 1_875;

export function gaussianNoise(length, seed) {
  if (!Number.isSafeInteger(length) || length < 0 || length > MAX_NOISE_VALUES) throw new Error('Invalid Sky noise dimensions');
  let state = seed || 0x6d2b79f5;
  const random = () => {
    state |= 0;
    state = (state + 0x6d2b79f5) | 0;
    let value = Math.imul(state ^ (state >>> 15), 1 | state);
    value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
    return ((value ^ (value >>> 14)) >>> 0) / 4_294_967_296;
  };
  const output = new Float32Array(length);
  for (let index = 0; index < length; index += 2) {
    const magnitude = Math.sqrt(-2 * Math.log(Math.max(Number.EPSILON, random())));
    const angle = 2 * Math.PI * random();
    output[index] = magnitude * Math.cos(angle);
    if (index + 1 < length) output[index + 1] = magnitude * Math.sin(angle);
  }
  return output;
}

function dispose(values) {
  for (const value of values) value?.dispose?.();
}

function validShape(tensor, shape) {
  return tensor && Array.isArray(tensor.dims) && tensor.dims.length === shape.length &&
    tensor.dims.every((value, index) => Number.isSafeInteger(value) && value > 0 && (shape[index] === null || value === shape[index]));
}

/** One bounded synthesis chunk. Caller owns sessions and must serialize runs. */
export async function inferSkyChunk({ ort, durationSession, decoderSession, tokens, speed = 1.05, seed = 0, sampleRate = 24_000 }) {
  if (!(tokens instanceof BigInt64Array) || !tokens.length || tokens.length > 4_096 ||
      !Number.isFinite(speed) || speed <= 0 || sampleRate !== 24_000) throw new Error('Invalid Sky synthesis input');
  const owned = [];
  let duration, decoded;
  try {
    const tokenTensor = new ort.Tensor('int64', tokens, [1, tokens.length]); owned.push(tokenTensor);
    const lengths = new ort.Tensor('int64', BigInt64Array.of(BigInt(tokens.length)), [1]); owned.push(lengths);
    const lengthScale = new ort.Tensor('float32', Float32Array.of(1 / Math.max(0.5, Math.min(2, speed))), []); owned.push(lengthScale);
    duration = await durationSession.run({ tokens: tokenTensor, lengths, length_scale: lengthScale });
    const mean = duration?.m_p_exp, logScale = duration?.logs_p_exp, mask = duration?.y_mask;
    if (!validShape(mean, [1, 192, null]) || !validShape(logScale, mean.dims) ||
        !validShape(mask, [1, 1, mean.dims[2]]) || mean.dims[2] > 1_875) throw new Error('Sky returned unsupported duration dimensions');
    const noise = new ort.Tensor('float32', gaussianNoise(192 * mean.dims[2], seed), mean.dims); owned.push(noise);
    const noiseScale = new ort.Tensor('float32', Float32Array.of(NOISE_SCALE), []); owned.push(noiseScale);
    decoded = await decoderSession.run({ m_p_exp: mean, logs_p_exp: logScale, y_mask: mask, zp_noise: noise, noise_scale: noiseScale });
    const waveform = decoded?.waveform;
    if (!waveform || !(waveform.data instanceof Float32Array) || !waveform.data.length || waveform.data.length > MAX_OUTPUT_SAMPLES) {
      throw new Error('Sky returned unsupported audio');
    }
    const pcm = new Float32Array(waveform.data);
    for (let i = 0; i < pcm.length; i++) {
      if (!Number.isFinite(pcm[i])) throw new Error('Sky returned non-finite audio');
      pcm[i] = Math.max(-1, Math.min(1, pcm[i]));
    }
    const fade = Math.min(Math.round(sampleRate * 0.005), Math.floor(pcm.length / 2));
    for (let i = 0; i < fade; i++) {
      const gain = fade === 1 ? 1 : i / (fade - 1);
      pcm[i] *= gain;
      pcm[pcm.length - i - 1] *= gain;
    }
    return pcm;
  } finally {
    if (decoded) dispose(Object.values(decoded));
    if (duration) dispose(Object.values(duration));
    dispose(owned);
  }
}
