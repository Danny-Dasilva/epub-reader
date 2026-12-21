// Exercise the real benchmark against an explicitly supplied production app
// and disposable CDP browser. This runs the real TTS model; it is not a mock.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';

if (!process.env.BENCH_URL || !process.env.BENCH_CDP_URL) {
  throw new Error('Set BENCH_URL to the production app and BENCH_CDP_URL to an isolated Chrome CDP endpoint');
}
const text = 'The lighthouse shines brightly.';
const result = spawnSync(process.execPath,
  ['rust-mobile/benchmarks/web-baseline.mjs', 'e2e/fixtures/sample.epub', '1'],
  { env: { ...process.env, BENCH_TTS_TEXT: text }, encoding: 'utf8', timeout: 300_000 });
if (result.error) throw result.error;
assert.equal(result.status, 0, result.stderr);
const output = JSON.parse(result.stdout);
assert.equal(output.environment.browserLocation, 'remote-cdp');
const trial = output.trials[0];
assert.notEqual(trial.inputText, text, 'test text must differ from the reader request');
assert.equal(trial.isolatedSameTextWorker.inputText, text);
assert.equal(trial.isolatedSameTextWorker.synthesis.length, 3);
for (const request of trial.isolatedSameTextWorker.synthesis) {
  assert.equal(request.inputText, text);
  assert.ok(request.samples > 0, 'real worker must return PCM');
}
console.log('Real web benchmark remote-CDP upload and matched-text synthesis: passed');
