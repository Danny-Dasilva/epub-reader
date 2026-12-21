import test from 'node:test';
import assert from 'node:assert/strict';
import { WordAlignmentClient } from './alignment-service.js';

class FakeWorker {
  messages = [];
  terminated = false;
  postMessage(message) { this.messages.push(message); }
  terminate() { this.terminated = true; }
  reply(value) { this.onmessage?.({ data: value }); }
}

test('copies input and delivers only the current worker response', async () => {
  const workers = [];
  const client = new WordAlignmentClient({ workerFactory: () => { const w = new FakeWorker(); workers.push(w); return w; } });
  const pcm = new Float32Array(600).fill(0.5);
  const result = client.align('hi', pcm);
  assert.notEqual(workers[0].messages[0].pcm, pcm);
  assert.equal(pcm[0], 0.5);
  await assert.rejects(client.align('other', pcm), /already running/);
  workers[0].reply({ id: 99, words: ['stale'] });
  const words = [{ sourceStart: 0, sourceEnd: 2, startFrame: 0, endFrame: 600 }];
  workers[0].reply({ id: workers[0].messages[0].id, words });
  assert.deepEqual(await result, words);
  client.close();
  assert.equal(workers[0].terminated, true);
});

test('cancellation terminates the worker and cannot resolve a later session', async () => {
  const workers = [];
  const client = new WordAlignmentClient({ workerFactory: () => { const w = new FakeWorker(); workers.push(w); return w; } });
  const abort = new AbortController();
  const first = client.align('hi', new Float32Array(600), { signal: abort.signal });
  abort.abort();
  await assert.rejects(first, { name: 'AbortError' });
  assert.equal(workers[0].terminated, true);
  const second = client.align('new', new Float32Array(600));
  workers[0].reply({ id: workers[0].messages[0].id, words: ['old'] });
  workers[1].reply({ id: workers[1].messages[0].id, words: ['new'] });
  assert.deepEqual(await second, ['new']);
  client.close();
});

test('abort during worker creation cannot queue work', async () => {
  const abort = new AbortController(), worker = new FakeWorker();
  const client = new WordAlignmentClient({ workerFactory: () => { abort.abort(); return worker; } });
  await assert.rejects(client.align('hi', new Float32Array(600), { signal: abort.signal }), { name: 'AbortError' });
  assert.equal(worker.terminated, true);
  assert.equal(worker.messages.length, 0);
});

test('prepare starts the worker without audio and reuses it for alignment', async () => {
  const worker = new FakeWorker();
  const client = new WordAlignmentClient({ workerFactory: () => worker });
  const ready = client.prepare();
  assert.equal(worker.messages[0].type, 'prepare');
  assert.equal('pcm' in worker.messages[0], false);
  await assert.rejects(client.align('hi', new Float32Array(600)), /already running/);
  worker.reply({ id: worker.messages[0].id, ready: true });
  await ready;
  const aligned = client.align('hi', new Float32Array(600));
  assert.equal(worker.messages[1].type, 'align');
  worker.reply({ id: worker.messages[1].id, words: [] });
  assert.deepEqual(await aligned, []);
  client.close();
});

test('cancelling preparation terminates the worker and rejects promptly', async () => {
  const worker = new FakeWorker(), controller = new AbortController();
  const client = new WordAlignmentClient({ workerFactory: () => worker });
  const pending = client.prepare({ signal: controller.signal });
  controller.abort();
  await assert.rejects(pending, { name: 'AbortError' });
  assert.equal(worker.terminated, true);
  worker.reply({ id: worker.messages[0].id, ready: true });
});
