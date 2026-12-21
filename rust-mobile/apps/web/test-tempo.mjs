import test from 'node:test';
import assert from 'node:assert/strict';
import { stretchTempo } from './tempo.js';

const sampleRate = 24_000;

test('tempo presets change duration and keep the fundamental in the passband', () => {
  const input = Float32Array.from({ length: sampleRate }, (_, frame) =>
    0.2 * Math.sin(frame * 2 * Math.PI * 440 / sampleRate));
  assert.equal(stretchTempo(input, sampleRate, 1), input);
  for (const speed of [0.5, 0.75, 1.25, 1.5, 2]) {
    const output = stretchTempo(input, sampleRate, speed);
    assert.equal(output.length, Math.round(input.length / speed));
    assert.ok(output.every(Number.isFinite));
    const start = 1_000, end = output.length - 1_000;
    let crossings = 0;
    for (let frame = start + 1; frame < end; frame++) {
      if (output[frame - 1] <= 0 && output[frame] > 0) crossings++;
    }
    const pitch = crossings * sampleRate / (end - start);
    assert.ok(Math.abs(pitch - 440) < 12, `${speed}× produced ${pitch} Hz`);
  }
});

test('silent and short model chunks keep finite samples and a valid duration', () => {
  for (const length of [1, 2, 11, 101, 951]) {
    for (const speed of [0.5, 2]) {
      const input = new Float32Array(length).fill(0.2);
      const output = stretchTempo(input, sampleRate, speed);
      assert.equal(output.length, Math.max(1, Math.round(length / speed)));
      assert.ok(output.every(sample => Math.abs(sample - 0.2) < 1e-6));
      assert.ok(stretchTempo(new Float32Array(length), sampleRate, speed).every(sample => sample === 0));
    }
  }
});
