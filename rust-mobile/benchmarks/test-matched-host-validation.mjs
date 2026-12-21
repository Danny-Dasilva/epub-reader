import { test } from 'node:test';
import assert from 'node:assert/strict';
import { validateTrial } from './validate-matched-host.mjs';

const text = 'A quote: "λ".\nNext sentence.';
function records() {
  const webRun = { inputText: text, ms: 30, samples: 24000, sampleRate: 24000, audioSeconds: 1 };
  const web = { trials: [{ isolatedSameTextWorker: { inputText: text, load: { ms: 2, backend: 'wasm' }, synthesis: Array.from({ length: 3 }, () => ({ ...webRun })) } }] };
  const leokani = { model: 'leokani-tts-7m-int8', input_text: text, sample_rate: 24000, load_ms: 5,
    runs: Array.from({ length: 3 }, () => ({ samples: 24000, audio_seconds: 1, g2p_ms: 2, synthesis_ms: 18, first_audio_ms: 20 })) };
  const phonon = { model: 'phonon-31m-en-q8', input_text: text, sample_rate: 24000, load_ms: 4,
    runs: Array.from({ length: 3 }, () => ({ samples: 24000, audio_seconds: 1, synthesis_ms: 20, first_audio_ms: 10 })) };
  return [web, leokani, phonon];
}

test('accepts matching input and consistent measurements', () => validateTrial(...records(), text));
test('rejects a different native text or missing PCM', () => {
  let [web, leo, pho] = records();
  pho.input_text = 'different';
  assert.throws(() => validateTrial(web, leo, pho, text), /invalid model, input/);
  [web, leo, pho] = records();
  leo.runs[0].samples = 0;
  assert.throws(() => validateTrial(web, leo, pho, text), /invalid PCM/);
});
test('rejects invalid timings and inconsistent waveform duration', () => {
  let [web, leo, pho] = records();
  pho.runs[1].first_audio_ms = 21;
  assert.throws(() => validateTrial(web, leo, pho, text), /first chunk/);
  [web, leo, pho] = records();
  web.trials[0].isolatedSameTextWorker.synthesis[1].audioSeconds = 9;
  assert.throws(() => validateTrial(web, leo, pho, text), /invalid PCM/);
  [web, leo, pho] = records();
  leo.runs[1].first_audio_ms = NaN;
  assert.throws(() => validateTrial(web, leo, pho, text), /invalid synthesis timing/);
});
