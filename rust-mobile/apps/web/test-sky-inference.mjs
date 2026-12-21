import { test } from 'node:test';
import assert from 'node:assert/strict';
import { gaussianNoise, inferSkyChunk } from './sky-inference.js';

function setup({ invalidShape = false, decoderFailure = false, invalidAudio = false } = {}) {
  const allocated = [];
  class Tensor {
    constructor(type, data, dims) { Object.assign(this, { type, data, dims, disposed: false }); allocated.push(this); }
    dispose() { this.disposed = true; }
  }
  const result = (dims, data = Float32Array.of(0)) => ({ dims, data, disposed: false, dispose() { this.disposed = true; } });
  const duration = { m_p_exp: result([1, 192, 1]), logs_p_exp: result(invalidShape ? [1, 191, 1] : [1, 192, 1]), y_mask: result([1, 1, 1]) };
  const wave = result([1, 1, 4], Float32Array.of(invalidAudio ? NaN : 0.5, 2, -2, -0.5));
  let calls = 0;
  return { ort: { Tensor }, durationSession: { async run() { return duration; } },
    decoderSession: { async run() { calls++; if (decoderFailure) throw new Error('decoder failed'); return { waveform: wave }; } },
    allocated, duration, wave, get calls() { return calls; } };
}
const tokens = BigInt64Array.of(0n, 1n, 0n);

test('seeded Sky noise is deterministic and bounded', () => {
  assert.deepEqual(gaussianNoise(8, 0), gaussianNoise(8, 0));
  assert.notDeepEqual(gaussianNoise(8, 0), gaussianNoise(8, 1));
  assert.throws(() => gaussianNoise(360_001, 0));
});

test('copies, validates, fades and disposes graph output', async () => {
  const state = setup();
  const pcm = await inferSkyChunk({ ...state, tokens });
  assert.deepEqual([...pcm], [0, 1, -1, -0]);
  assert.equal(state.calls, 1);
  assert.ok(state.allocated.every(t => t.disposed));
  assert.ok(Object.values(state.duration).every(t => t.disposed));
  assert.equal(state.wave.disposed, true);
});

test('rejects malformed graph results and disposes on failure', async () => {
  for (const options of [{ invalidShape: true }, { decoderFailure: true }, { invalidAudio: true }]) {
    const state = setup(options);
    await assert.rejects(inferSkyChunk({ ...state, tokens }));
    assert.ok(state.allocated.every(t => t.disposed));
    assert.ok(Object.values(state.duration).every(t => t.disposed));
    if (options.invalidShape) assert.equal(state.calls, 0);
    if (options.invalidAudio) assert.equal(state.wave.disposed, true);
  }
});
