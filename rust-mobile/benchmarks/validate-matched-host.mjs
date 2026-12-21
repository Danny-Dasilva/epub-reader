// Validate run identity and measurement boundaries, not acoustic quality.
import { readFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const finiteNonnegative = value => typeof value === 'number' && Number.isFinite(value) && value >= 0;
const count = value => Number.isSafeInteger(value) && value > 0;

function validateAudio(samples, rate, seconds, label) {
  if (!count(samples) || !count(rate) || !Number.isFinite(seconds) || seconds <= 0 ||
      Math.abs(seconds - samples / rate) > 1e-6) {
    throw new Error(`${label}: invalid PCM sample count, rate, or duration`);
  }
}

export function validateTrial(web, leokani, phonon, expected) {
  const isolated = web?.trials?.[0]?.isolatedSameTextWorker;
  if (isolated?.inputText !== expected || !Array.isArray(isolated.synthesis) || isolated.synthesis.length !== 3 ||
      !finiteNonnegative(isolated.load?.ms) || typeof isolated.load?.backend !== 'string' || !isolated.load.backend) {
    throw new Error('Web worker trial has an invalid input or load record');
  }
  for (const run of isolated.synthesis) {
    if (run.inputText !== expected || !finiteNonnegative(run.ms)) throw new Error('Web worker synthesis mismatch');
    validateAudio(run.samples, run.sampleRate, run.audioSeconds, 'web');
  }
  for (const [name, run, model] of [['leokani', leokani, 'leokani-tts-7m-int8'], ['phonon', phonon, 'phonon-31m-en-q8']]) {
    if (run?.model !== model || run.input_text !== expected || !finiteNonnegative(run.load_ms) ||
        !count(run.sample_rate) || !Array.isArray(run.runs) || run.runs.length !== 3) {
      throw new Error(`${name}: invalid model, input, or load record`);
    }
    for (const synth of run.runs) {
      validateAudio(synth.samples, run.sample_rate, synth.audio_seconds, name);
      if (!finiteNonnegative(synth.first_audio_ms) || !finiteNonnegative(synth.synthesis_ms)) {
        throw new Error(`${name}: invalid synthesis timing`);
      }
      if (name === 'phonon' && synth.first_audio_ms > synth.synthesis_ms) {
        throw new Error('phonon: first chunk cannot follow completed synthesis');
      }
      if (name === 'leokani' && (!finiteNonnegative(synth.g2p_ms) ||
          Math.abs(synth.first_audio_ms - synth.g2p_ms - synth.synthesis_ms) > 1e-6)) {
        throw new Error('leokani: first audio must include frontend and synthesis');
      }
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [out, expected] = process.argv.slice(2);
  if (!out || expected === undefined) throw new Error('usage: validate-matched-host.mjs OUTPUT_DIR EXPECTED_TEXT');
  for (let i = 1; i <= 3; i++) {
    const files = ['web', 'leokani', 'phonon'].map(name => `${out}/${name}-${i}.json`);
    const records = await Promise.all(files.map(async file => JSON.parse(await readFile(file, 'utf8'))));
    validateTrial(...records, expected);
  }
}
