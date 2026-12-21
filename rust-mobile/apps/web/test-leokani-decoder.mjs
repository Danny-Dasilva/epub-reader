import { test } from 'node:test';
import assert from 'node:assert/strict';
import { decodeSpectrum } from './leokani-decoder.js';

// Compute a few output samples directly from the inverse DFT and overlap-add,
// independently of the FFT implementation. Include two overlapping frames
// and nonzero phases to exercise the real and imaginary butterflies.
test('decoder agrees with a direct inverse DFT across frame overlap', () => {
  const frames = 2, bins = [0, 1, 7, 128, 512], fft = 1024, hop = 300, pad = 362;
  const magnitude = new Float32Array(513 * frames), phase = new Float32Array(magnitude.length);
  for (const bin of bins) for (let frame = 0; frame < frames; frame++) {
    magnitude[bin * frames + frame] = (bin + 1) / 1000 + frame / 10;
    phase[bin * frames + frame] = bin === 512 ? 0 : (bin + frame) / 7;
  }
  const pcm = decodeSpectrum(magnitude, phase, frames);
  assert.equal(pcm.length, frames * hop);
  for (const outputIndex of [0, 17, 150, 299, 300, 450, 599]) {
    const at = outputIndex + pad;
    let total = 0, envelope = 0;
    for (let frame = 0; frame < frames; frame++) {
      const n = at - frame * hop;
      if (n < 0 || n >= fft) continue;
      let value = 0;
      for (const bin of bins) {
        const angle = phase[bin * frames + frame] + 2 * Math.PI * bin * n / fft;
        const factor = bin === 0 || bin === fft / 2 ? 1 : 2;
        value += factor * magnitude[bin * frames + frame] * Math.cos(angle);
      }
      const window = 0.5 - 0.5 * Math.cos(2 * Math.PI * n / fft);
      total += value / fft * window;
      envelope += window * window;
    }
    assert.ok(Math.abs(pcm[outputIndex] - total / envelope) < 1e-7, `sample ${outputIndex}`);
  }
});

test('decoder rejects malformed and non-finite spectrum values', () => {
  assert.throws(() => decodeSpectrum(new Float32Array(512), new Float32Array(512), 1), /dimensions/);
  const magnitude = new Float32Array(513), phase = new Float32Array(513);
  magnitude[4] = Infinity;
  assert.throws(() => decodeSpectrum(magnitude, phase, 1), /non-finite/);
  magnitude[4] = 1; phase[4] = NaN;
  assert.throws(() => decodeSpectrum(magnitude, phase, 1), /non-finite/);
});
