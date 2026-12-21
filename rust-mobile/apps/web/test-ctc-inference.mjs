import test from 'node:test';
import assert from 'node:assert/strict';
import { CtcInference } from './ctc-inference.js';

class FakeWorker {
  messages = [];
  terminated = false;
  postMessage(message) { this.messages.push(message); }
  terminate() { this.terminated = true; }
  reply(message) { this.onmessage({ data: message }); }
}
const tick = () => new Promise(resolve => setImmediate(resolve));

test('single-flight requests preserve caller samples and reuse a session', async () => {
  const workers = [];
  const client = new CtcInference({ workerFactory: () => { const worker = new FakeWorker(); workers.push(worker); return worker; } });
  const samples = new Float32Array(400).fill(0.25);
  const result = client.infer(samples);
  await assert.rejects(client.infer(samples), /already running/);
  const worker = workers[0];
  assert.equal(worker.messages[0].type, 'init');
  worker.reply({ id: worker.messages[0].id, ready: true });
  await tick();
  const inference = worker.messages[1];
  assert.equal(inference.type, 'infer');
  assert.notEqual(inference.samples, samples);
  assert.equal(samples[0], 0.25);
  worker.reply({ id: inference.id, frames: 1, vocab: 32, scores: new Float32Array(32) });
  assert.equal((await result).frames, 1);
  const again = client.infer(samples);
  await tick();
  assert.equal(workers.length, 1);
  assert.equal(worker.messages[2].type, 'infer');
  worker.reply({ id: worker.messages[2].id, frames: 1, vocab: 32, scores: new Float32Array(32) });
  await again;
  client.close();
  assert.equal(worker.terminated, true);
});

test('abort terminates the worker and stale replies cannot resolve a new session', async () => {
  const workers = [];
  const client = new CtcInference({ workerFactory: () => { const worker = new FakeWorker(); workers.push(worker); return worker; } });
  const controller = new AbortController();
  const old = client.infer(new Float32Array(400), { signal: controller.signal });
  controller.abort();
  await assert.rejects(old, { name: 'AbortError' });
  assert.equal(workers[0].terminated, true);
  const next = client.infer(new Float32Array(400));
  const worker = workers[1];
  workers[0].reply({ id: worker.messages[0].id, ready: true });
  assert.equal(client.ready, false);
  worker.reply({ id: worker.messages[0].id, ready: true });
  await tick();
  worker.reply({ id: worker.messages[1].id, frames: 1, vocab: 32, scores: new Float32Array(32) });
  await next;
  client.close();
});

test('invalid, oversized and already-aborted input does not create a worker', async () => {
  let starts = 0;
  const client = new CtcInference({ workerFactory: () => { starts++; return new FakeWorker(); } });
  await assert.rejects(client.infer(new Float32Array(399)), /invalid/);
  await assert.rejects(client.infer(new Float32Array(320_001)), /invalid/);
  const invalid = new Float32Array(400); invalid[2] = NaN;
  await assert.rejects(client.infer(invalid), /invalid/);
  const controller = new AbortController(); controller.abort();
  await assert.rejects(client.infer(new Float32Array(400), { signal: controller.signal }), { name: 'AbortError' });
  assert.equal(starts, 0);
});

test('aborting a running inference terminates the session and ignores its late result', async () => {
  const workers = [];
  const client = new CtcInference({ workerFactory: () => { const worker = new FakeWorker(); workers.push(worker); return worker; } });
  const controller = new AbortController();
  const active = client.infer(new Float32Array(400), { signal: controller.signal });
  const oldWorker = workers[0];
  oldWorker.reply({ id: oldWorker.messages[0].id, ready: true });
  await tick();
  const oldRequest = oldWorker.messages[1];
  controller.abort();
  await assert.rejects(active, { name: 'AbortError' });
  assert.equal(oldWorker.terminated, true);
  const next = client.infer(new Float32Array(400));
  const newWorker = workers[1];
  oldWorker.reply({ id: oldRequest.id, frames: 1, vocab: 32, scores: new Float32Array(32) });
  newWorker.reply({ id: newWorker.messages[0].id, ready: true });
  await tick();
  newWorker.reply({ id: newWorker.messages[1].id, frames: 1, vocab: 32, scores: new Float32Array(32) });
  assert.equal((await next).frames, 1);
  client.close();
});

test('prepare and inference share one load and reuse the ready session', async () => {
  const workers = [];
  const client = new CtcInference({ workerFactory: () => { const worker = new FakeWorker(); workers.push(worker); return worker; } });
  const ready = client.prepare();
  const another = client.prepare();
  const inference = client.infer(new Float32Array(400));
  const worker = workers[0];
  assert.equal(workers.length, 1);
  assert.deepEqual(worker.messages.map(message => message.type), ['init']);
  worker.reply({ id: worker.messages[0].id, ready: true });
  await Promise.all([ready, another]);
  await tick();
  assert.deepEqual(worker.messages.map(message => message.type), ['init', 'infer']);
  worker.reply({ id: worker.messages[1].id, frames: 1, vocab: 32, scores: new Float32Array(32) });
  assert.equal((await inference).frames, 1);
  await client.prepare();
  assert.equal(worker.messages.length, 2);
  client.close();
});

test('aborting shared preparation terminates all waiters without reviving stale workers', async () => {
  const workers = [];
  const client = new CtcInference({ workerFactory: () => { const worker = new FakeWorker(); workers.push(worker); return worker; } });
  const controller = new AbortController();
  const old = client.prepare({ signal: controller.signal });
  const joined = client.infer(new Float32Array(400));
  controller.abort();
  await assert.rejects(old, { name: 'AbortError' });
  await assert.rejects(joined, { name: 'AbortError' });
  assert.equal(workers[0].terminated, true);
  const fresh = client.prepare();
  workers[0].reply({ id: workers[0].messages[0].id, ready: true });
  assert.equal(client.ready, false);
  workers[1].reply({ id: workers[1].messages[0].id, ready: true });
  await fresh;
  assert.equal(client.ready, true);
  client.close();
});
