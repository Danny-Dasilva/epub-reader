import { test } from 'node:test';
import assert from 'node:assert/strict';
import { LeokaniClient } from './leokani-client.js';

test('worker progress does not settle the audio request or revive a cancelled client', async () => {
  let worker;
  globalThis.Worker = class {
    constructor() { worker = this; }
    postMessage(message) { this.message = message; }
    terminate() { this.terminated = true; }
  };
  const seen = [];
  const client = new LeokaniClient({ onProgress: progress => seen.push(progress.phase) });
  let settled = false;
  const request = client.synthesizeAligned('hello', { signal: new AbortController().signal }).then(value => { settled = true; return value; });
  const id = worker.message.id;
  worker.onmessage({ data: { id, progress: { phase: 'loading' } } });
  await Promise.resolve();
  assert.equal(settled, false);
  worker.onmessage({ data: { id, progress: { phase: 'synthesizing' } } });
  worker.onmessage({ data: { id, pcm: new Float32Array([0.2]), timing: null } });
  assert.equal((await request).pcm.length, 1);
  assert.deepEqual(seen, ['loading', 'synthesizing']);
  client.close();
  worker.onmessage({ data: { id, progress: { phase: 'loading' } } });
  assert.deepEqual(seen, ['loading', 'synthesizing']);
  assert.equal(worker.terminated, true);
});
