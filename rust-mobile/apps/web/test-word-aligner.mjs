import test from 'node:test';
import assert from 'node:assert/strict';
import { WordAligner } from './word-aligner.js';

function mockCore(words) {
  return {
    phonon_transcript_json: () => JSON.stringify(words),
    ctc_preprocess_24khz: () => new Float32Array(1600),
    ctc_align_json: (_scores, _vocab, tokens) => JSON.stringify(Array.from(tokens, (_, i) => [i * 2, i * 2 + 1])),
  };
}
function inference() {
  return { calls: 0, closed: false,
    async infer() { this.calls++; return { frames: 100, vocab: 32, scores: new Float32Array(3200) }; },
    close() { this.closed = true; },
  };
}

test('maps UTF-8 source bytes and holds one number group through CTC gaps', async () => {
  const core = mockCore([
    { spoken: 'hi', source: [3, 5] },
    { spoken: 'four', source: [6, 8] },
    { spoken: 'four', source: [6, 8] },
  ]);
  const worker = inference();
  const aligner = new WordAligner({ core, inference: worker });
  const words = await aligner.align('É Hi 44', new Float32Array(48_000));
  assert.deepEqual(words, [
    { sourceStart: 3, sourceEnd: 5, startFrame: 0, endFrame: 1440 },
    { sourceStart: 6, sourceEnd: 8, startFrame: 2880, endFrame: 11040 },
  ]);
  aligner.close();
  assert.equal(worker.closed, true);
});

test('rejects invalid source, model, alignment and input rather than fabricating ranges', async () => {
  for (const source of [[1, 2], [0, 99], [4, 3]]) {
    const worker = inference();
    const aligner = new WordAligner({ core: mockCore([{ spoken: 'hi', source }]), inference: worker });
    await assert.rejects(aligner.align('É Hi', new Float32Array(1000)));
    assert.equal(worker.calls, 0);
  }
  const words = [{ spoken: 'hi', source: [0, 2] }, { spoken: 'no', source: [1, 3] }];
  await assert.rejects(new WordAligner({ core: mockCore(words), inference: inference() }).align('Hi!', new Float32Array(1000)), /overlapping/);
  const badCore = mockCore([{ spoken: 'hi', source: [0, 2] }]);
  badCore.ctc_align_json = () => '[[0,2],[1,3]]';
  await assert.rejects(new WordAligner({ core: badCore, inference: inference() }).align('Hi', new Float32Array(1000)), /invalid CTC token frames/);
  const aligner = new WordAligner({ core: mockCore([{ spoken: 'hi', source: [0, 2] }]), inference: inference() });
  await assert.rejects(aligner.align('Hi', new Float32Array(480_001)), /20 seconds/);
  await assert.rejects(aligner.align('x'.repeat(65_537), new Float32Array(1000)), /text length/);
  const nonfinite = new Float32Array(1000); nonfinite[5] = NaN;
  await assert.rejects(aligner.align('Hi', nonfinite), /finite/);
});

test('cancellation propagates while the inference worker is running', async () => {
  let started;
  const ready = new Promise(resolve => { started = resolve; });
  const worker = { infer(_samples, { signal }) {
    started();
    return new Promise((_resolve, reject) => signal.addEventListener('abort', () => reject(new DOMException('cancelled', 'AbortError')), { once: true }));
  }, close() {} };
  const aligner = new WordAligner({ core: mockCore([{ spoken: 'hi', source: [0, 2] }]), inference: worker });
  const controller = new AbortController();
  const pending = aligner.align('Hi', new Float32Array(1000), { signal: controller.signal });
  await ready;
  controller.abort();
  await assert.rejects(pending, { name: 'AbortError' });
});
