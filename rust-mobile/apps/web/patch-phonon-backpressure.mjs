// Apply an opt-in bounded PCM queue to the pinned phonon-tts browser runtime.
// Refuse unknown upstream source rather than silently producing a partial patch.
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

const dir = process.argv[2];
if (!dir) throw new Error('Usage: node patch-phonon-backpressure.mjs PACKAGE_DIR');
function replaceOnce(source, before, after, label) {
  const index = source.indexOf(before);
  if (index < 0 || source.indexOf(before, index + before.length) >= 0)
    throw new Error(`Expected exactly one ${label} in pinned phonon-tts source`);
  return source.slice(0, index) + after + source.slice(index + before.length);
}
const indexPath = join(dir, 'index.js'), workerPath = join(dir, 'worker.js');
let index = await readFile(indexPath, 'utf8');
let worker = await readFile(workerPath, 'utf8');
index = replaceOnce(index, "const { voice = this.#defaultVoice, temperature = 0.3, signal } = options;",
  "const { voice = this.#defaultVoice, temperature = 0.3, signal, backpressure = false } = options;", 'stream options');
index = replaceOnce(index, "this.#worker.postMessage({ type: 'generate', id, text, voice, temperature, seed });",
  "this.#worker.postMessage({ type: 'generate', id, text, voice, temperature, seed, backpressure });", 'generate message');
index = replaceOnce(index, '    const stream = {\n      sampleRate: this.sampleRate,',
  "    const acknowledge = () => { if (backpressure && started && !finished) this.#worker.postMessage({ type: 'credit', id }); };\n    const stream = {\n      sampleRate: this.sampleRate,", 'stream object');
index = replaceOnce(index, '            if (buffered.length) yield buffered.shift();',
  '            if (buffered.length) { const pcm = buffered.shift(); acknowledge(); yield pcm; }', 'buffer consumption');
worker = replaceOnce(worker, 'const cancelled = new Set();',
  'const cancelled = new Set();\n// Credits limit unconsumed PCM only when the caller opts in.\nconst pcmFlow = new Map();', 'cancellation state');
worker = replaceOnce(worker, 'async function handleGenerate(id, { text, voice, temperature, seed }) {',
  'async function handleGenerate(id, { text, voice, temperature, seed, backpressure }) {', 'worker generate arguments');
worker = replaceOnce(worker, '  let stepMsMin = Infinity;\n  try {',
  '  let stepMsMin = Infinity;\n  const flow = backpressure ? { credits: 64, wake: null } : null;\n  if (flow) pcmFlow.set(id, flow);\n  try {', 'flow setup');
worker = replaceOnce(worker, '        const s0 = performance.now();\n        // One frame on the CPU,',
  '        while (flow && flow.credits <= 0 && !cancelled.has(id)) {\n          await new Promise(resolve => { flow.wake = resolve; });\n          flow.wake = null;\n        }\n        if (cancelled.has(id)) { stats.cancelled = true; break outer; }\n        const s0 = performance.now();\n        // One frame on the CPU,', 'flow wait');
worker = replaceOnce(worker, "        post({ type: 'chunk', id, pcm }, [pcm.buffer]);",
  "        if (flow) flow.credits--;\n        post({ type: 'chunk', id, pcm }, [pcm.buffer]);", 'chunk publication');
worker = replaceOnce(worker, '    cancelled.delete(id);\n  }',
  '    cancelled.delete(id);\n    pcmFlow.delete(id);\n  }', 'flow cleanup');
worker = replaceOnce(worker, "  if (type === 'cancel') {\n    cancelled.add(id);\n    return;\n  }",
  "  if (type === 'cancel') {\n    cancelled.add(id);\n    pcmFlow.get(id)?.wake?.();\n    return;\n  }\n  if (type === 'credit') {\n    const flow = pcmFlow.get(id);\n    if (flow) { flow.credits++; flow.wake?.(); }\n    return;\n  }", 'flow messages');
await writeFile(indexPath, index);
await writeFile(workerPath, worker);
