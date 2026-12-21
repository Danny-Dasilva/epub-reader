import test from 'node:test';
import assert from 'node:assert/strict';
import { LeokaniClient } from './leokani-client.js';

class FakeWorker {
  static instances = [];
  constructor() { this.messages = []; this.terminated = false; FakeWorker.instances.push(this); }
  postMessage(message) { this.messages.push(message); }
  terminate() { this.terminated = true; }
  respond(data) { this.onmessage({ data }); }
}
globalThis.Worker = FakeWorker;

test('worker yields bounded chunks only as the consumer requests them', async () => {
  const client = new LeokaniClient(), controller = new AbortController();
  const stream = client.stream('Hello.', { signal: controller.signal });
  const iterator = stream[Symbol.asyncIterator]();
  const first = iterator.next();
  const worker = FakeWorker.instances.at(-1), id = worker.messages[0].id;
  worker.respond({ id: id + 1, pcm: new Float32Array([0.5]) });
  worker.respond({ id, pcm: new Float32Array([0.25]) });
  assert.deepEqual(Array.from((await first).value), [0.25]);
  assert.equal(worker.messages.length, 1, 'next chunk must wait for consumer');
  const second = iterator.next();
  assert.deepEqual(worker.messages[1], { id, next: true });
  worker.respond({ id, pcm: new Float32Array([0.75]) });
  assert.deepEqual(Array.from((await second).value), [0.75]);
  const last = iterator.next();
  worker.respond({ id, done: true });
  assert.equal((await last).done, true);
  client.close();
  assert.equal(worker.terminated, true);
});

test('stop terminates in-flight inference and late output is ignored', async () => {
  const client = new LeokaniClient(), controller = new AbortController();
  const stream = client.stream('Hello.', { signal: controller.signal });
  const iterator = stream[Symbol.asyncIterator](), waiting = iterator.next();
  const worker = FakeWorker.instances.at(-1), id = worker.messages[0].id;
  controller.abort();
  stream.cancel();
  await assert.rejects(waiting, { name: 'AbortError' });
  worker.respond({ id, pcm: new Float32Array([0.5]) });
  assert.equal(worker.terminated, true);
  assert.equal(client.pending.size, 0);
});

test('worker failures reject and subsequent sessions get independent workers', async () => {
  const first = new LeokaniClient(), controller = new AbortController();
  const promise = first.stream('bad', { signal: controller.signal })[Symbol.asyncIterator]().next();
  const worker = FakeWorker.instances.at(-1), id = worker.messages[0].id;
  worker.respond({ id, error: 'Missing voice assets' });
  await assert.rejects(promise, /Missing voice assets/);
  first.close();
  const second = new LeokaniClient();
  assert.notEqual(second.worker, worker);
  second.close();
});

test('aligned request retains model intervals with the matching PCM', async () => {
  const client = new LeokaniClient(), controller = new AbortController();
  const result = client.synthesizeAligned('Hi.', { signal: controller.signal });
  const worker = FakeWorker.instances.at(-1);
  assert.equal(worker.messages[0].aligned, true);
  const timing = { ranges: [{ sourceStart: 0, sourceEnd: 2, startFrame: 0, endFrame: 1 }], warning: null };
  worker.respond({ id: worker.messages[0].id, pcm: new Float32Array([0.5]), timing });
  assert.deepEqual(await result, { pcm: new Float32Array([0.5]), timing });
  client.close();
});
