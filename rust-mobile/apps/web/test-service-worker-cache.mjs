import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import vm from 'node:vm';

const script = await readFile(new URL('./sw.js', import.meta.url), 'utf8');
const origin = 'https://reader.example';
const voiceUrl = `${origin}/app/vendor/leokani/model.onnx`;

function environment({ failPut = false } = {}) {
  const entries = new Map();
  const handlers = {};
  let claimed = false, fetched = false;
  const key = request => typeof request === 'string' ? new URL(request, `${origin}/app/`).href : request.url;
  const makeCache = name => ({
    data: new Map(),
    async addAll() {},
    async keys() { return [...this.data.keys()].map(url => ({ url })); },
    async match(request) { return this.data.get(key(request)); },
    async put(request, response) {
      if (failPut && name === 'narrator-rust-web-voices-v1') throw new Error('quota');
      this.data.set(key(request), response);
    },
  });
  const caches = {
    async open(name) { if (!entries.has(name)) entries.set(name, makeCache(name)); return entries.get(name); },
    async keys() { return [...entries.keys()]; },
    async delete(name) { return entries.delete(name); },
  };
  const self = {
    location: { origin }, registration: { scope: `${origin}/app/` },
    clients: { async claim() { claimed = true; } }, async skipWaiting() {},
    addEventListener(type, callback) { handlers[type] = callback; },
  };
  vm.runInNewContext(script, { self, caches, URL, fetch: async () => { fetched = true; throw new Error('offline'); } });
  return { caches, entries, handlers, claimed: () => claimed, fetched: () => fetched };
}

async function activate(env) {
  let pending;
  env.handlers.activate({ waitUntil(promise) { pending = promise; } });
  await pending;
}

async function readVoice(env, url = voiceUrl) {
  let pending;
  env.handlers.fetch({ request: { method: 'GET', url }, respondWith(promise) { pending = promise; } });
  return await pending;
}

test('shell update migrates cached voice and keeps it usable offline', async () => {
  const env = environment();
  const old = await env.caches.open('narrator-rust-web-shell-v48');
  await old.put(voiceUrl, { body: 'model bytes' });
  await activate(env);
  assert.equal(env.claimed(), true);
  assert.equal(env.entries.has('narrator-rust-web-shell-v48'), false);
  assert.equal((await readVoice(env)).body, 'model bytes');
  assert.equal(env.fetched(), false);
});

test('Sky model remains available after a shell migration', async () => {
  const env = environment();
  const skyUrl = `${origin}/app/vendor/sky/decode.onnx`;
  const old = await env.caches.open('narrator-rust-web-shell-v97');
  await old.put(skyUrl, { body: 'Sky model bytes' });
  await activate(env);
  assert.equal(env.entries.has('narrator-rust-web-shell-v97'), false);
  assert.equal((await readVoice(env, skyUrl)).body, 'Sky model bytes');
  assert.equal(env.fetched(), false);
});

test('failed migration retains the old offline voice', async () => {
  const env = environment({ failPut: true });
  const old = await env.caches.open('narrator-rust-web-shell-v48');
  await old.put(voiceUrl, { body: 'model bytes' });
  await activate(env);
  assert.equal(env.entries.has('narrator-rust-web-shell-v48'), true);
  assert.equal((await readVoice(env)).body, 'model bytes');
  assert.equal(env.fetched(), false);
});
