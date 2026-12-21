// Synthetic CPU microbenchmark; pass a decoder module path as the first argument.
import { performance } from 'node:perf_hooks';
import { createHash } from 'node:crypto';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';

const path = process.argv[2];
if (!path) throw new Error('usage: node leokani-decoder-microbench.mjs DECODER');
const { decodeSpectrum } = await import(pathToFileURL(resolve(path)).href);
const frames = 300;
const magnitude = new Float32Array(513 * frames);
const phase = new Float32Array(magnitude.length);
let seed = 12345;
for (let i = 0; i < magnitude.length; i++) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  magnitude[i] = (seed / 4294967296) * 0.1;
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  phase[i] = (seed / 4294967296) * 6.28 - 3.14;
}
for (let i = 0; i < 2; i++) decodeSpectrum(magnitude, phase, frames);
const timings = [];
let pcm;
for (let i = 0; i < 7; i++) {
  const start = performance.now();
  pcm = decodeSpectrum(magnitude, phase, frames);
  timings.push(performance.now() - start);
}
console.log(JSON.stringify({ frames, samples: pcm.length, timingsMs: timings,
  sha256: createHash('sha256').update(new Uint8Array(pcm.buffer, pcm.byteOffset, pcm.byteLength)).digest('hex') }, null, 2));
