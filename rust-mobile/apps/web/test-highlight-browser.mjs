// Browser UI/audio-clock integration with deterministic fake audio and alignment.
import { stopPlayback, usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true, args: ['--autoplay-policy=no-user-gesture-required'], ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await usePhonon(page);
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/vendor/phonon-tts/index.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: `
      export class PhononTTS { static async load() { return { sampleRate: 24000,
        stream(text, options = {}) { if (!options.preparation) (window.spoken ??= []).push(text); return { cancel() {},
          async *[Symbol.asyncIterator]() { if (options.preparation) { if (!options.signal.aborted) await new Promise(resolve => options.signal.addEventListener('abort', resolve, { once: true })); return; } if (window.emptySynthesis) { yield new Float32Array(); return; } yield new Float32Array(72000); if (window.failSynthesis) throw new Error('synthetic failure'); } }; }
      }; } }` });
    if (path === '/alignment-service.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: `
      export class WordAlignmentClient { async align(text) {
        if (window.failAlignment) throw new Error('unsupported transcript');
        if (text.startsWith('Chapter 1')) return [
          {sourceStart: 0, sourceEnd: 7, startFrame: 0, endFrame: 26400},
          {sourceStart: 8, sourceEnd: 9, startFrame: 26400, endFrame: 48000},
        ];
        return [{sourceStart: 0, sourceEnd: 7, startFrame: 0, endFrame: 48000}];
      } close() {} }` });
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try { return route.fulfill({ status: 200, contentType: file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html', body: await readFile(join(root, file)) }); }
    catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#chapter').disabled);
  assert.equal(await page.locator('#word-mode').isChecked(), false);
  await page.locator('#reader-options > summary').click(); await page.locator('#word-mode').check();
  assert.equal(await page.locator('#word-note').isVisible(), true);
  await page.locator('#reader-options > summary').click();
  await page.locator('#sentence-1').click();
  await page.waitForFunction(() => CSS.highlights?.has('narrator-spoken-word'));
  const painted = await page.evaluate(() => [...CSS.highlights.get('narrator-spoken-word')].map(range => range.toString()));
  assert.deepEqual(painted, ['Chapter']);
  const colors = await page.evaluate(() => {
    const style = getComputedStyle(document.querySelector('#sentence-1'), '::highlight(narrator-spoken-word)');
    return { background: style.backgroundColor, text: style.color, source: document.documentElement.dataset.wordTiming };
  });
  assert.deepEqual(colors, { background: 'rgb(39, 151, 110)', text: 'rgb(10, 10, 10)', source: 'asr' });
  const themeColors = await page.evaluate(() => {
    const root = document.documentElement;
    const originalTheme = root.getAttribute('data-theme');
    const originalSource = root.dataset.wordTiming;
    const results = [];
    for (const theme of ['dark', 'light', 'sepia']) {
      for (const source of ['model', 'asr']) {
        root.dataset.theme = theme; root.dataset.wordTiming = source;
        const style = getComputedStyle(document.querySelector('#sentence-1'), '::highlight(narrator-spoken-word)');
        results.push([theme, source, style.backgroundColor, style.color]);
      }
    }
    if (originalTheme === null) root.removeAttribute('data-theme'); else root.setAttribute('data-theme', originalTheme);
    root.dataset.wordTiming = originalSource;
    return results;
  });
  assert.deepEqual(themeColors, [
    ['dark', 'model', 'rgb(89, 47, 129)', 'rgb(229, 229, 229)'],
    ['dark', 'asr', 'rgb(39, 151, 110)', 'rgb(10, 10, 10)'],
    ['light', 'model', 'rgb(186, 230, 253)', 'rgb(26, 26, 26)'],
    ['light', 'asr', 'rgb(110, 231, 183)', 'rgb(10, 10, 10)'],
    ['sepia', 'model', 'rgb(232, 212, 138)', 'rgb(26, 22, 18)'],
    ['sepia', 'asr', 'rgb(110, 231, 183)', 'rgb(10, 10, 10)'],
  ]);
  assert.equal(await page.locator('#sentence-1.selected.audio-active').count(), 1);
  await page.locator('#play').click();
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  await page.waitForTimeout(100);
  assert.deepEqual(await page.evaluate(() => [...CSS.highlights.get('narrator-spoken-word')].map(range => range.toString())), ['Chapter']);
  await page.locator('#play').click();
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  await page.waitForTimeout(100);
  assert.deepEqual(await page.evaluate(() => [...CSS.highlights.get('narrator-spoken-word')].map(range => range.toString())), ['Chapter']);
  await page.waitForFunction(() => [...(CSS.highlights.get('narrator-spoken-word') ?? [])][0]?.toString() === '1');
  const spoken = await page.evaluate(() => {
    const sentence = document.querySelector('#sentence-1');
    return {
      prefix: [...(CSS.highlights.get('narrator-spoken-prefix') ?? [])].map(range => range.toString()),
      color: getComputedStyle(sentence, '::highlight(narrator-spoken-prefix)').color,
    };
  });
  assert.deepEqual(spoken, { prefix: ['Chapter '], color: 'rgb(163, 163, 163)' });
  await page.waitForFunction(() => !CSS.highlights.has('narrator-spoken-word'), null, { timeout: 3500 });
  assert.equal(await page.evaluate(() => CSS.highlights.has('narrator-spoken-prefix')), false);
  await stopPlayback(page);
  assert.equal(await page.evaluate(() => CSS.highlights.has('narrator-spoken-word')), false);
  assert.equal(await page.locator('#word-mode').isEnabled(), true);
  const unicode = await page.evaluate(async () => {
    const { setSpokenWord } = await import('/word-highlight.js');
    const root = document.createElement('span');
    root.innerHTML = '<span>Ca</span><b>fé</b>';
    document.body.append(root);
    const good = setSpokenWord(root, 'Café', { sourceStart: 0, sourceEnd: 5 });
    const selected = [...CSS.highlights.get('narrator-spoken-word')].map(range => range.toString());
    root.innerHTML = '<span>Café</span><i> mo</i><b>cha</b> cold';
    const original = root.innerHTML;
    setSpokenWord(root, 'Café mocha cold', { sourceStart: 6, sourceEnd: 11 });
    const prefix = [...CSS.highlights.get('narrator-spoken-prefix')].map(range => range.toString());
    const word = [...CSS.highlights.get('narrator-spoken-word')].map(range => range.toString());
    const unchanged = root.innerHTML === original;
    root.textContent = 'e\u0301';
    const rejected = !setSpokenWord(root, 'e\u0301', { sourceStart: 0, sourceEnd: 1 });
    const cleared = !CSS.highlights.has('narrator-spoken-prefix') && !CSS.highlights.has('narrator-spoken-word');
    root.remove();
    return { good, selected, prefix, word, unchanged, rejected, cleared };
  });
  assert.deepEqual(unicode, { good: true, selected: ['Café'], prefix: ['Café '], word: ['mocha'], unchanged: true, rejected: true, cleared: true });

  // Failed alignment does not suppress or regenerate the produced audio.
  const resetVoiceCache = () => page.evaluate(async () => {
    const db = await new Promise((resolve, reject) => {
      const open = indexedDB.open('narrator-rust-web');
      open.onsuccess = () => resolve(open.result);
      open.onerror = () => reject(open.error);
    });
    try {
      await new Promise((resolve, reject) => {
        const tx = db.transaction(['prepared-speech', 'prepared-speech-usage'], 'readwrite');
        tx.oncomplete = resolve;
        tx.onabort = () => reject(tx.error);
        tx.objectStore('prepared-speech').clear();
        tx.objectStore('prepared-speech-usage').clear();
      });
    } finally { db.close(); }
    const voice = document.querySelector('#voice');
    voice.value = 'leokani'; voice.dispatchEvent(new Event('change', { bubbles: true }));
    voice.value = 'phonon'; voice.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await resetVoiceCache();
  await page.evaluate(() => { window.failAlignment = true; window.spoken = []; window.audioSamples = 0;
    const original = AudioBuffer.prototype.copyToChannel;
    AudioBuffer.prototype.copyToChannel = function (data, ...args) { window.audioSamples += data.length; return original.call(this, data, ...args); };
  });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.audioSamples >= 72000);
  assert.equal(await page.evaluate(() => window.spoken.filter(text => text === window.spoken[0]).length), 1);
  // PCM can be copied before its scheduled playback time. The sentence
  // warning is intentionally shown on the audio clock, not at enqueue.
  await page.waitForFunction(() => document.querySelector('#status').textContent.includes('Word highlighting unavailable'));
  assert.match(await page.locator('#status').textContent(), /Word highlighting unavailable/);
  await stopPlayback(page);
  await resetVoiceCache();

  // A generation failure after PCM preserves the buffered audio and reports
  // the error only after the Web Audio rendering clock has drained it.
  await page.evaluate(() => { window.failAlignment = false; window.failSynthesis = true; window.audioSamples = 0; });
  const started = Date.now();
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#status').textContent.startsWith('Playback failed:'), null, { timeout: 10_000 });
  assert.ok(Date.now() - started >= 2500, 'failure reported before the three-second buffer drained');
  assert.ok(await page.evaluate(() => window.audioSamples >= 72000));
  await page.evaluate(() => { window.failSynthesis = false; window.emptySynthesis = true; });
  await page.locator('#reader-options > summary').click(); await page.locator('#word-mode').uncheck(); await page.locator('#reader-options > summary').click();
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#status').textContent === 'Playback failed: Speech synthesis produced no audio');
  console.log('Browser experimental highlighting: audio clock, selection, cancellation and fail-closed audio passed');
} finally { await browser.close(); }
