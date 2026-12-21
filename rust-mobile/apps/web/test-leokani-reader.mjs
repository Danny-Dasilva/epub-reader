// Real WASM frontend and inference, fake output device. This does not listen.
import { choosePlaybackRate, stopPlayback } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { mkdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
let failModule = false;
const server = createServer(async (request, response) => {
  const url = new URL(request.url, 'http://localhost');
  const path = decodeURIComponent(url.pathname);
  if (path.includes('..')) return response.writeHead(400).end();
  const baselinePrefix = '/without-terminal-timing/';
  const baseline = path.startsWith(baselinePrefix);
  const file = path === '/' ? 'index.html' : path.slice(baseline ? baselinePrefix.length : 1);
  if (baseline && file === 'pkg/reader_web.js') return response.writeHead(404).end();
  if (process.env.LEOKANI_OLD_FRONTEND && file === 'vendor/leokani/frontend.mjs' && url.search) return response.writeHead(404).end();
  if (process.env.LEOKANI_PREVIOUS_FRONTEND && file === 'vendor/leokani/frontend.mjs') {
    if (url.search === '?v=16' || url.search === '?v=15') return response.writeHead(404).end();
    if (url.search === '?v=14') return response.writeHead(200, { 'content-type': 'text/javascript' }).end(await readFile(process.env.LEOKANI_PREVIOUS_FRONTEND));
  }
  if (failModule && file === 'vendor/leokani/espeak-probe.mjs') return response.writeHead(404).end();
  try {
    const body = await readFile(join(root, file));
    const type = file.endsWith('.wasm') ? 'application/wasm' : /\.(m?js)$/.test(file) ? 'text/javascript' : file.endsWith('.json') ? 'application/json' : 'text/html';
    response.writeHead(200, { 'content-type': type }).end(body);
  } catch { response.writeHead(404).end(); }
});
await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
let browser;
try {
  browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
  const page = await browser.newPage();
  await page.addInitScript(() => {
    window.contexts = [];
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.scheduled = 0; this.stopped = 0; window.contexts.push(this); }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel(pcm) { if (!pcm.length || !pcm.every(Number.isFinite)) throw Error('invalid PCM'); } }; }
      createBufferSource() { const owner = this; return { connect() {}, stop() { owner.stopped++; }, start() { owner.scheduled++; } }; }
    };
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const chooseVoice = async (target, value) => {
    await target.locator('#reader-options > summary').click();
    await target.selectOption('#voice', value);
    await target.locator('#reader-options > summary').click();
  };
  const captureTiming = (path, speedPercent) => page.evaluate(({ path, speedPercent }) => new Promise((resolve, reject) => {
    const worker = new Worker(path, { type: 'module' });
    worker.onerror = error => { worker.terminate(); reject(error.message); };
    worker.onmessage = async ({ data }) => {
      worker.terminate();
      if (data.error) { reject(data.error); return; }
      try {
        const pcmHash = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', data.pcm)),
          byte => byte.toString(16).padStart(2, '0')).join('');
        resolve({ length: data.pcm.length, timing: data.timing, pcmHash, speedPercent: data.speedPercent });
      } catch (error) { reject(error); }
    };
    worker.postMessage({ id: 1, text: 'The lighthouse shines brightly.', aligned: true, speedPercent });
  }), { path, speedPercent });
  const timed = await captureTiming('./leokani.worker.js');
  const faster = await captureTiming('./leokani.worker.js', 150);
  assert.ok(faster.length < timed.length, `Leokani ignored 1.5× generation: ${faster.length} frames against ${timed.length}`);
  assert.equal(faster.speedPercent, 150);
  assert.equal(faster.timing.warning, null);
  assert.equal(faster.timing.ranges.length, 4);
  assert.ok(faster.timing.ranges.every(word => word.startFrame >= 0 && word.endFrame > word.startFrame && word.endFrame <= faster.length));
  console.log(`Leokani model produced ${timed.length} samples at 1× and ${faster.length} at 1.5× with four valid word spans`);
  const baseline = await captureTiming('./without-terminal-timing/leokani.worker.js');
  assert.ok(timed.length > 0);
  assert.equal(timed.timing.warning, null);
  assert.equal(timed.timing.ranges.length, 4);
  assert.ok(timed.timing.ranges.every(word => word.startFrame >= 0 && word.endFrame > word.startFrame && word.endFrame <= timed.length));
  assert.equal(timed.pcmHash, baseline.pcmHash);
  assert.deepEqual(timed.timing.ranges.slice(0, -1), baseline.timing.ranges.slice(0, -1));
  const originalEnd = baseline.timing.ranges.at(-1).endFrame;
  const finalWord = timed.timing.ranges.at(-1);
  assert.ok(originalEnd - finalWord.endFrame >= 720 && originalEnd - finalWord.endFrame <= 4320);
  assert.equal(finalWord.startFrame, baseline.timing.ranges.at(-1).startFrame);
  await page.evaluate(async () => {
    const { SpeechPlayer } = await import('./speech.js');
    const { setSpokenWord } = await import('./word-highlight.js');
    const root = document.createElement('span'); root.id = 'timing-probe';
    root.innerHTML = '<b>The</b> lighthouse shines brightly.'; document.body.append(root);
    window.timingProbe = new SpeechPlayer(() => {});
    window.timingProbe.play([{ chapter: 0, start: 0, text: root.textContent }], () => {}, {
      onWarning: message => { window.timingWarning = message; },
      onWord: (_segment, range) => setSpokenWord(root, root.textContent, range),
    }, 'leokani');
  });
  await page.waitForFunction(() => window.contexts[0]?.scheduled > 0, { timeout: 120000 });
  await page.evaluate(frame => { window.contexts[0].currentTime = .05 + frame / 24000; },
    Math.floor((timed.timing.ranges[0].startFrame + timed.timing.ranges[0].endFrame) / 2));
  await page.waitForFunction(() => CSS.highlights?.has('narrator-spoken-word'));
  assert.deepEqual(await page.evaluate(() => [...CSS.highlights.get('narrator-spoken-word')].map(range => range.toString())), ['The']);
  await page.evaluate(frame => { window.contexts[0].currentTime = .05 + frame / 24000; }, finalWord.endFrame - 120);
  await page.waitForFunction(() => [...(CSS.highlights.get('narrator-spoken-word') ?? [])].some(range => range.toString() === 'brightly'));
  await page.evaluate(frame => { window.contexts[0].currentTime = .05 + frame / 24000; }, finalWord.endFrame + 120);
  await page.waitForFunction(() => !CSS.highlights.has('narrator-spoken-word'));
  console.log(`Leokani cleared the final CSS highlight ${(originalEnd - finalWord.endFrame) / 24} ms earlier. PCM hash ${timed.pcmHash} matched.`);
  assert.equal(await page.evaluate(() => window.timingWarning ?? null), null);
  await page.evaluate(() => { window.timingProbe.stop(); document.querySelector('#timing-probe').remove(); window.contexts = []; });
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  await chooseVoice(page, 'leokani');
  assert.equal(await page.locator('#word-mode').isDisabled(), false);
  await page.locator('#reader-options > summary').click();
  await page.locator('#word-mode').check();
  assert.match(await page.locator('#word-note').textContent(), /model estimates/i);
  await page.locator('#reader-options > summary').click();
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.scheduled > 0, { timeout: 120000 });
  await page.locator('.chapter-details > summary').click();
  assert.match(await page.locator('#chapter-time').textContent(), /^Chapter time: ~/);
  assert.match(await page.locator('#reading-pace').textContent(), /^Estimated pace: /);
  assert.equal(await page.locator('#estimated-finish').isVisible(), true);
  assert.equal(await page.locator('#status').textContent(), 'Starting playback…');
  assert.equal(await page.locator('#word-mode').isDisabled(), true);
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.state === 'suspended');
  assert.equal(await page.locator('#estimated-finish').isHidden(), true);
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.state === 'running');
  assert.equal(await page.locator('#estimated-finish').isVisible(), true);
  await chooseVoice(page, 'phonon');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.evaluate(() => window.contexts[0].state), 'closed');
  assert.ok(await page.evaluate(() => window.contexts[0].stopped) > 0);
  // Cancel an in-flight model initialization. A later worker response must not
  // schedule audio after the session or its context has been closed.
  await chooseVoice(page, 'leokani');
  const settingsSummary = page.locator('#reader-options > summary');
  await settingsSummary.click();
  await page.selectOption('#generation-rate', '90');
  await settingsSummary.click();
  await page.locator('#play').click();
  await stopPlayback(page);
  await page.waitForTimeout(1500);
  assert.equal(await page.evaluate(() => window.contexts[1].scheduled), 0);
  assert.equal(await page.evaluate(() => window.contexts[1].state), 'closed');
  await page.locator('#play').click();
  await page.selectOption('#chapter', '1');
  const scheduledAtNavigation = await page.evaluate(() => window.contexts[2].scheduled);
  await page.waitForTimeout(1500);
  assert.equal(await page.evaluate(() => window.contexts[2].scheduled), scheduledAtNavigation, 'chapter navigation prevents later scheduling');
  assert.equal(await page.evaluate(() => window.contexts[2].state), 'closed');
  await settingsSummary.click();
  await page.selectOption('#generation-rate', '100');
  await settingsSummary.click();

  const prepared = await page.evaluate(async () => {
    const { SpeechPlayer } = await import('./speech.js');
    const { preparedKey } = await import('./prepared-model.js');
    const player = new SpeechPlayer(() => {});
    const texts = ['The lighthouse shines brightly.', 'The ocean rolls gently.', 'Morning brings the sun.', 'It is 2.5 meters.',
      'It has 2.5 meters.', 'It has 2.5 meters, the lighthouse shines.',
      'There are 2:1.', 'There are 2:1, the lighthouse shines.', 'She has a dog.', 'It has an apple.',
      'We walk to 2.5 beaches.', 'They went to 2.5 stores, then stopped.', 'We go to eat 2.5 meals.',
      'The rate is 2.5%.', 'It was 2.5%, then fell.', 'The fee is 1,000%.'];
    const states = [];
    const loading = [];
    await player.preload(texts.map((text, start) => ({ chapter: 0, start, text })), 'leokani', state => {
      states.push(state.phase);
      if (state.phase === 'loading') loading.push([state.progress.file, state.progress.loaded, state.progress.total]);
    });
    const entries = texts.map(text => player.prepared.get(preparedKey('leokani', text))?.chunks ?? []);
    return { states, loading, entries: entries.map((chunks, i) => ({ samples: chunks.reduce((count, chunk) => count + chunk.pcm.length, 0),
      terminalEndFrame: chunks.at(-1)?.timing?.ranges?.at(-1)?.endFrame,
      ranges: chunks.flatMap(chunk => chunk.timing?.ranges ?? []).length,
      words: chunks.flatMap(chunk => chunk.timing?.ranges ?? []).map(range =>
        new TextDecoder().decode(new TextEncoder().encode(texts[i]).slice(range.sourceStart, range.sourceEnd))),
      warnings: chunks.map(chunk => chunk.timing?.warning).filter(Boolean) })) };
  });
  assert.ok(prepared.states.includes('retained'));
  assert.ok(prepared.states.includes('loading'));
  assert.deepEqual(prepared.loading, [['Leokani metadata', 0, 3], ['Leokani pronunciation', 1, 3], ['Leokani speech model', 2, 3]]);
  console.log('Leokani reported all three initialization stages before chapter preparation');
  assert.ok(prepared.states.lastIndexOf('preparing') > prepared.states.indexOf('loading'));
  assert.equal(prepared.states.filter(phase => phase === 'retained').length, 16);
  assert.ok(prepared.entries.every(entry => entry.samples > 0));
  assert.equal(prepared.entries[0].ranges, 4);
  assert.equal(prepared.entries[0].samples, timed.length);
  assert.equal(prepared.entries[0].terminalEndFrame, finalWord.endFrame, 'the prepared entry keeps the same final mark as live synthesis');
  assert.deepEqual(prepared.entries.slice(0, 3).map(entry => entry.ranges), [4, 4, 4]);
  assert.deepEqual(prepared.entries[1].words, ['The', 'ocean', 'rolls', 'gently']);
  assert.deepEqual(prepared.entries[1].warnings, []);
  assert.deepEqual(prepared.entries[3].words, ['It', 'is', '2.5', 'meters']);
  assert.deepEqual(prepared.entries[3].warnings, []);
  assert.deepEqual(prepared.entries[4].words, ['It', 'has', '2.5', 'meters']);
  assert.deepEqual(prepared.entries[5].words, ['It', 'has', '2.5', 'meters', 'the', 'lighthouse', 'shines']);
  assert.deepEqual(prepared.entries[4].warnings, []);
  assert.deepEqual(prepared.entries[5].warnings, []);
  assert.ok(prepared.entries[6].warnings.length > 0);
  assert.ok(prepared.entries[7].warnings.length > 0);
  assert.deepEqual(prepared.entries[7].words, ['the', 'lighthouse', 'shines']);
  assert.deepEqual(prepared.entries[8].words, ['She', 'has', 'a', 'dog']);
  assert.deepEqual(prepared.entries[9].words, ['It', 'has', 'an', 'apple']);
  assert.deepEqual(prepared.entries[8].warnings, []);
  assert.deepEqual(prepared.entries[9].warnings, []);
  assert.deepEqual(prepared.entries[10].words, ['We', 'walk', 'to', '2.5', 'beaches']);
  assert.deepEqual(prepared.entries[11].words, ['They', 'went', 'to', '2.5', 'stores', 'then', 'stopped']);
  assert.deepEqual(prepared.entries[12].words, ['We', 'go', 'to', 'eat', '2.5', 'meals']);
  assert.deepEqual(prepared.entries[10].warnings, []);
  assert.deepEqual(prepared.entries[11].warnings, []);
  assert.deepEqual(prepared.entries[12].warnings, []);
    assert.deepEqual(prepared.entries[13].words, ['The', 'rate', 'is', '2.5%']);
    assert.deepEqual(prepared.entries[14].words, ['It', 'was', '2.5%', 'then', 'fell']);
    assert.deepEqual(prepared.entries[15].words, ['The', 'fee', 'is', '1,000%']);
    assert.deepEqual(prepared.entries[13].warnings, []);
    assert.deepEqual(prepared.entries[14].warnings, []);
    assert.deepEqual(prepared.entries[15].warnings, []);
  const currency = await page.evaluate(async () => {
    const { SpeechPlayer } = await import('./speech.js');
    const { preparedKey } = await import('./prepared-model.js');
    const player = new SpeechPlayer(() => {});
    const texts = ['He has $1,000.', 'It cost €5.', 'They paid $1,000, then left.'];
    await player.preload(texts.map((text, start) => ({ chapter: 0, start, text })), 'leokani');
    return texts.map(text => {
      const chunks = player.prepared.get(preparedKey('leokani', text))?.chunks ?? [];
      const encoded = new TextEncoder().encode(text);
      return { words: chunks.flatMap(chunk => chunk.timing?.ranges ?? []).map(range =>
        new TextDecoder().decode(encoded.slice(range.sourceStart, range.sourceEnd))),
        warnings: chunks.map(chunk => chunk.timing?.warning).filter(Boolean),
        samples: chunks.reduce((count, chunk) => count + chunk.pcm.length, 0) };
    });
  });
  assert.ok(currency.every(entry => entry.samples > 0));
  // Both the current frontend and the v9 fallback support currency ranges.
  assert.deepEqual(currency.map(entry => entry.words), [
    ['He', 'has', '$1,000'], ['It', 'cost', '€5'], ['They', 'paid', '$1,000', 'then', 'left']]);
  assert.ok(currency.every(entry => entry.warnings.length === 0));

  const retimed = await page.evaluate(async () => {
    const { SpeechPlayer } = await import('./speech.js');
    const { preparedKey, withPreparedAudio } = await import('./prepared-model.js');
    const player = new SpeechPlayer(() => {});
    const text = 'The lighthouse shines brightly.';
    const segments = [{ chapter: 0, start: 0, text }];
    await player.preload(segments, 'leokani');
    const normal = player.prepared.get(preparedKey('leokani', text));
    player.setGenerationSpeed(150, 'leokani');
    const oldSpeedPresent = player.prepared.get(preparedKey('leokani', text)) !== null;
    await player.preload(segments, 'leokani');
    const fast = player.prepared.get(preparedKey('leokani', text, true, 150));
    const source = { sampleRate: 24000, streamAligned() { throw new Error('Expected retained 1.5× speech'); } };
    const cached = withPreparedAudio(source, player.prepared, 'leokani', 150);
    const replay = [];
    for await (const part of cached.streamAligned(text, { signal: new AbortController().signal })) replay.push(part);
    return { normal: normal.chunks[0].pcm.length, faster: fast.chunks[0].pcm.length, oldSpeedPresent,
      samePcm: replay[0].pcm === fast.chunks[0].pcm, timings: replay[0].timing };
  });
  assert.deepEqual(retimed, { normal: timed.length, faster: faster.length, oldSpeedPresent: false,
    samePcm: true, timings: faster.timing });

  await page.setViewportSize({ width: 320, height: 640 });
  await page.selectOption('#chapter', '0');
  const options = page.locator('#reader-options > summary');
  const generation = page.getByRole('combobox', { name: 'TTS speed', exact: true });
  await options.click();
  assert.equal(await generation.inputValue(), '100');
  await choosePlaybackRate(page, 1.25);
  await options.click();
  const contextIndex = await page.evaluate(() => window.contexts.length);
  await page.locator('#play').click();
  await page.waitForFunction(index => window.contexts[index]?.scheduled > 0, contextIndex);
  const position = await page.locator('#chapter-track').inputValue();
  await options.click();
  await generation.selectOption('150');
  await page.waitForFunction(index => window.contexts[index]?.state === 'closed', contextIndex);
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.locator('#chapter-track').inputValue(), position);
  assert.equal(await page.locator('#playback-rate').textContent(), '1.25×');
  assert.match(await page.locator('#status').textContent(), /TTS speed changed/);
  await page.selectOption('#voice', 'sky');
  assert.equal(await generation.inputValue(), '105');
  await page.selectOption('#voice', 'leokani');
  assert.equal(await generation.inputValue(), '150');
  if (process.env.NARRATOR_RUN_OUT) {
    await mkdir(process.env.NARRATOR_RUN_OUT, { recursive: true });
    await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'leokani-generation-speed-320.png') });
  }
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.waitForFunction(() => !!navigator.serviceWorker.controller);
  await page.context().setOffline(true);
  await page.reload();
  assert.equal(await page.locator('#voice').inputValue(), 'leokani');
  await options.click();
  assert.equal(await generation.inputValue(), '150');
  assert.equal(await page.locator('#playback-rate').textContent(), '1.25×');
  await page.context().setOffline(false);
  console.log('Leokani speed change retained the reading position, preserved playback speed and restored both settings offline');

  // A fresh page has no staged module in its cache; an asset failure must be
  // visible and leave the voice selector recoverable.
  failModule = true;
  const missing = await browser.newPage();
  await missing.goto(`http://127.0.0.1:${server.address().port}/`);
  await missing.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await missing.waitForFunction(() => !document.querySelector('#play').disabled);
  await chooseVoice(missing, 'leokani');
  await missing.locator('#play').click();
  await missing.waitForFunction(() => document.querySelector('#status').textContent.startsWith('Playback failed:'));
  assert.equal(await missing.getByRole('progressbar', { name: 'Voice loading' }).count(), 0);
  assert.match(await missing.locator('#status').textContent(), /Leokani voice unavailable/);
  assert.equal(await missing.locator('#play').textContent(), 'Play');
  await chooseVoice(missing, 'phonon');
  assert.equal(await missing.locator('#voice').inputValue(), 'phonon');
  await missing.close();
  console.log('Leokani real WASM playback, pause/resume, voice switch, stop, seek and missing assets: passed');
} finally {
  if (browser) await browser.close();
  await new Promise(resolve => server.close(resolve));
}
