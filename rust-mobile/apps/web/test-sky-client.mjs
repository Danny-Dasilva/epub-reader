import test from 'node:test';
import assert from 'node:assert/strict';
import { SkyClient } from './sky-client.js';
import { LeokaniClient } from './leokani-client.js';
class FakeWorker {
  constructor(url) { this.url = url; this.messages = []; this.terminated = false; FakeWorker.last = this; }
  postMessage(message) { this.messages.push(message); }
  terminate() { this.terminated = true; }
  respond(data) { this.onmessage({ data }); }
}
globalThis.Worker = FakeWorker;

test('Sky streams with backpressure and exposes CTC alignment rather than guessed timing', async () => {
  const client = new SkyClient(), controller = new AbortController();
  assert.equal(client.sampleRate, 24_000);
  assert.equal(client.streamAligned, undefined);
  const iterator = client.stream('Hello.', { signal: controller.signal })[Symbol.asyncIterator]();
  const first = iterator.next(), worker = FakeWorker.last, id = worker.messages[0].id;
  assert.equal(worker.url, './sky.worker.js');
  assert.equal(worker.messages[0].speedPercent, 105);
  worker.respond({ id, pcm: new Float32Array([0.5]) });
  assert.deepEqual([...((await first).value)], [0.5]);
  assert.equal(worker.messages.length, 1);
  const last = iterator.next();
  assert.deepEqual(worker.messages[1], { id, next: true });
  worker.respond({ id, done: true });
  assert.equal((await last).done, true);
  client.close();
  assert.equal(worker.terminated, true);
});

test('Sky sends the selected generation speed and rejects unsupported presets', async () => {
  assert.throws(() => new SkyClient({ speedPercent: 101 }), /Invalid/);
  const client = new SkyClient({ speedPercent: 150 });
  const iterator = client.stream('Hello.', { signal: new AbortController().signal })[Symbol.asyncIterator]();
  const pending = iterator.next(), worker = FakeWorker.last;
  assert.equal(worker.messages[0].speedPercent, 150);
  worker.respond({ id: worker.messages[0].id, done: true, speedPercent: 150 });
  assert.equal((await pending).done, true);
  client.close();
});

test('an older worker cannot silently return default-speed audio for a different speed', async () => {
  for (const [Client, legacy] of [[SkyClient, 105], [LeokaniClient, 100]]) {
    for (const receivedSpeed of [undefined, legacy]) {
      const client = new Client({ speedPercent: 150 });
      const iterator = client.stream('Hello.', { signal: new AbortController().signal })[Symbol.asyncIterator]();
      const pending = iterator.next(), worker = FakeWorker.last;
      assert.equal(worker.messages[0].speedPercent, 150);
      worker.respond({ id: worker.messages[0].id, pcm: new Float32Array([0.5]), speedPercent: receivedSpeed });
      await assert.rejects(pending, /version mismatch/);
      assert.equal(worker.terminated, true);
    }
  }
});

test('an older Leokani worker remains usable at 1×', async () => {
  const client = new LeokaniClient();
  const pending = client.synthesizeAligned('Hello.', { signal: new AbortController().signal });
  const worker = FakeWorker.last;
  assert.equal(worker.messages[0].speedPercent, 100);
  worker.respond({ id: worker.messages[0].id, pcm: new Float32Array([0.5]), timing: null });
  assert.deepEqual([...(await pending).pcm], [0.5]);
  client.close();
});

test('stopping Sky rejects pending inference and ignores late output', async () => {
  const client = new SkyClient(), controller = new AbortController();
  const iterator = client.stream('Hello.', { signal: controller.signal })[Symbol.asyncIterator]();
  const pending = iterator.next(), worker = FakeWorker.last, id = worker.messages[0].id;
  controller.abort(); client.close();
  await assert.rejects(pending, { name: 'AbortError' });
  worker.respond({ id, pcm: new Float32Array([0.5]) });
  assert.equal(worker.terminated, true);
});
