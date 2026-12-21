import { choosePlaybackRate, stopPlayback, usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { mkdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const output = process.env.NARRATOR_RUN_OUT;
let oversizedWorkerText = null;
let voiceWorkerStarts = 0;
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ hasTouch: true });
  await usePhonon(page);
  await page.addInitScript(() => {
    // These fixtures replace PCM for the same sentences and deliberately
    // force misses in the in-memory cache. Leave disk replay to its own suite.
    const getKey = IDBObjectStore.prototype.getKey;
    IDBObjectStore.prototype.getKey = function (query) {
      if (this.name === 'prepared-speech') throw new DOMException('Audio storage disabled for this fixture', 'QuotaExceededError');
      return getKey.call(this, query);
    };
    window.requests = [];
    window.alignments = [];
    window.holdPreparation = true;
    window.contexts = [];
    window.AudioContext = class {
      constructor() { this.currentTime = 0; this.state = 'suspended'; this.destination = {}; this.scheduled = 0; window.contexts.push(this); }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createGain() { return { gain: { value: 1, setValueAtTime() {}, cancelScheduledValues() {} }, connect() {}, disconnect() {} }; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { const owner = this; return { connect() {}, stop() {}, start() { owner.scheduled++; } }; }
    };
  });
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/leokani.worker.js') {
      voiceWorkerStarts++;
      return route.fulfill({ contentType: 'text/javascript', body: `
      self.onmessage = ({ data }) => {
        if (data.next) return self.postMessage({ id: data.id, done: true });
        self.postMessage({ id: data.id, progress: { phase: 'loading' } });
        setTimeout(() => {
          self.postMessage({ id: data.id, progress: { phase: 'synthesizing' } });
          const frames = data.text === ${JSON.stringify(oversizedWorkerText)} ? 2097153 : 24000;
          self.postMessage({ id: data.id, pcm: new Float32Array(frames), timing: null });
        }, 300);
      };` });
    }
    if (path === '/vendor/phonon-tts/index.js') return route.fulfill({ contentType: 'text/javascript', body: `
      export class PhononTTS { static async load() { return { sampleRate: 24000,
        stream(text, options = {}) { window.requests.push({ text, preparation: !!options.preparation });
          return { cancel() {}, async *[Symbol.asyncIterator]() {
            if (options.preparation && (window.holdPreparation || text === window.holdPreparationText)) {
              window.holdPreparation = false;
              if (text === window.holdPreparationText) window.holdPreparationText = null;
              await new Promise(resolve => { window.releasePreparation = resolve; options.signal.addEventListener('abort', resolve, { once: true }); });
              if (options.signal.aborted) return;
            }
            if (!options.preparation && text === window.holdPlaybackText) {
              window.holdPlaybackText = null;
              await new Promise(resolve => { window.releasePlayback = resolve; options.signal.addEventListener('abort', resolve, { once: true }); });
              if (options.signal.aborted) return;
            }
            let frames = 24000;
            if (options.preparation && window.oversizedPreparationText) {
              if (text === window.oversizedPreparationText) frames = 2_097_153;
            } else if (options.preparation) frames = window.preparationFrames ?? 24000;
            if (options.preparation && text === window.failedPreparationText) {
              yield new Float32Array(256);
              throw new Error('no pronounceable text');
            }
            yield new Float32Array(frames).fill(0.1);
          } };
        } }; } }` });
    if (path === '/alignment-service.js') return route.fulfill({ contentType: 'text/javascript', body: `
      export class WordAlignmentClient {
        async align(text, _pcm, { signal }) {
          window.alignments.push(text);
          if (window.alignments.length === 1) {
            await new Promise(resolve => {
              window.releaseAlignment = resolve;
              signal.addEventListener('abort', resolve, { once: true });
            });
          }
          return [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 12000 }];
        }
        close() {}
      }` });
    if (path === '/sentence-audio-cache.js') {
      const source = await readFile(join(root, 'sentence-audio-cache.js'), 'utf8');
      return route.fulfill({ contentType: 'text/javascript', body: source + `
        const admit = SentenceAudioCache.prototype.admit;
        SentenceAudioCache.prototype.admit = function(...args) {
          window.clearPreparedCache = () => this.clear();
          window.preparedCacheBytes = () => this.bytes;
          return admit.apply(this, args);
        };
      ` });
    }
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try { return route.fulfill({ status: 200, contentType: file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html', body: await readFile(join(root, file)) }); }
    catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => window.releasePreparation);
  const compactCoverage = page.locator('#chapter-tts-compact');
  assert.equal(await compactCoverage.isHidden(), true);
  await page.setViewportSize({ width: 320, height: 640 });
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  assert.equal(await compactCoverage.isVisible(), true);
  assert.equal(await compactCoverage.textContent(), 'TTS 0/13');
  assert.match(await page.locator('#chapter-queue').textContent(), /0 ready · preparing 1 · [1-9]\d* waiting/);
  assert.match(await page.locator('#chapter-track').evaluate(el => el.style.getPropertyValue('--timeline-background')), /--timeline-waiting/);
  assert.match(await page.locator('#chapter-retained').textContent(), /^Retained audio: 0\//);
  const coldTrack = page.locator('#chapter-track');
  const coldBounds = await coldTrack.boundingBox();
  const coldPosition = await coldTrack.inputValue();
  const largeTextPositions = new Map();
  async function checkLargeTextPlayer(state) {
    const viewport = page.viewportSize();
    const previousSize = await page.evaluate(() => {
      const style = document.documentElement.style;
      const previous = style.fontSize;
      style.fontSize = '175%';
      return previous;
    });
    for (const width of [481, 768]) {
      await page.setViewportSize({ width, height: 700 });
      await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
      const controls = await page.evaluate(wide => {
        const measure = selector => {
          const element = document.querySelector(selector);
          const rect = element.getBoundingClientRect();
          const target = document.elementFromPoint(rect.left + rect.width / 2, rect.bottom - 2);
          const hitArea = element.closest('.chapter-details-toggle') ?? element;
          const visible = rect.width > 0 && rect.height > 0 && hitArea.contains(target);
          return { top: rect.top, bottom: rect.bottom, visible };
        };
        return {
          queue: measure('#chapter-queue'), track: measure('#chapter-track'),
          position: measure('#chapter-position'), details: measure('.chapter-details summary'),
          tts: measure(wide ? '#chapter-tts' : '#chapter-tts-compact'), play: measure('#play'),
        };
      }, width >= 768);
      assert.ok(Object.values(controls).every(region => region.visible), JSON.stringify({ state, width, controls }));
      assert.ok(controls.queue.bottom <= controls.track.top && controls.details.bottom <= controls.play.top);
      const positions = [controls.track.top, controls.play.top];
      if (largeTextPositions.has(width)) assert.deepEqual(positions, largeTextPositions.get(width));
      else largeTextPositions.set(width, positions);
      if (state === 'paused' && width === 768) {
        const position = await coldTrack.inputValue();
        const stats = page.locator('#chapter-stats');
        await stats.focus();
        assert.ok(await stats.evaluate(element => element === document.activeElement));
        await page.keyboard.press('ArrowDown');
        assert.equal(await coldTrack.inputValue(), position, 'Scrolling inline statistics must preserve the playhead');
        await page.locator('#play').focus();
      }
    }
    await page.setViewportSize(viewport);
    await page.evaluate(size => { document.documentElement.style.fontSize = size; }, previousSize);
  }
  await checkLargeTextPlayer('preparing');
  await page.mouse.move(coldBounds.x + coldBounds.width / 26, coldBounds.y + coldBounds.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'Preparing · 1/13');
  assert.equal(await coldTrack.inputValue(), coldPosition);
  assert.equal((await page.evaluate(() => window.contexts)).length, 0);
  await page.mouse.move(0, 0);
  const input = await page.context().newCDPSession(page);
  await input.send('Input.dispatchTouchEvent', {
    type: 'touchStart',
    touchPoints: [{ x: coldBounds.x + coldBounds.width / 26, y: coldBounds.y + coldBounds.height / 2 }],
  });
  assert.equal(await page.locator('#chapter-preview-position').textContent(), 'Seek to sentence 1/13');
  assert.equal(await page.locator('#chapter-preview-state').textContent(), 'Preparing');
  await input.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] });
  await input.detach();
  assert.equal(await page.locator('#chapter-seek-preview').isHidden(), true);
  assert.equal(await coldTrack.inputValue(), coldPosition);
  assert.equal((await page.evaluate(() => window.contexts)).length, 0);
  console.log('PASS mouse hover and held touch show the selected sentence is preparing without committing a seek or starting playback');
  await page.evaluate(() => { window.holdPreparation = true; window.releasePreparation(); });
  await page.waitForFunction(() => /1 ready · preparing 2/.test(document.querySelector('#chapter-queue').textContent));
  assert.equal(await compactCoverage.textContent(), 'TTS 1/13');
  assert.equal(await page.locator('.chapter-details').evaluate(el => el.open), false);
  if (output) await page.screenshot({ path: join(output, 'compact-stopped-coverage.png') });
  await page.evaluate(() => { document.documentElement.style.removeProperty('font-size'); });
  await page.setViewportSize({ width: 1280, height: 720 });
  const preparingTrack = await page.locator('#chapter-track').evaluate(el => el.style.getPropertyValue('--timeline-background'));
  assert.match(preparingTrack, /--timeline-preparing/);
  assert.match(preparingTrack, /--timeline-waiting/);
  assert.match(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /1 ready · preparing 2/);
  await page.locator('.chapter-details summary').click();
  await page.waitForFunction(() => document.querySelector('#chapter-tts').textContent === 'TTS: 1/13 (8%)');
  assert.match(await page.locator('.timeline-key').innerText(), /TTS Ready.*Queued.*Preparing.*Waiting/s);
  const track = page.locator('#chapter-track');
  await track.evaluate(el => el.addEventListener('pointerdown', event => { window.testPointerId = event.pointerId; }, { once: true }));
  const rect = await track.boundingBox();
  const total = Number(await track.getAttribute('max'));
  await page.mouse.move(rect.x + rect.width * 1.5 / total, rect.y + rect.height / 2);
  await page.mouse.down();
  assert.match(await page.locator('#chapter-preview-position').textContent(), /^Seek to sentence 2\/\d+$/);
  assert.equal(await page.locator('#chapter-preview-state').textContent(), 'Preparing');
  await page.evaluate(() => window.releasePreparation());
  await page.waitForFunction(() => document.querySelector('#chapter-preview-state').textContent === 'TTS Ready');
  assert.match(await track.evaluate(el => el.style.getPropertyValue('--timeline-background')), /--timeline-retained/);
  await track.evaluate(el => el.dispatchEvent(new PointerEvent('pointercancel', { pointerId: window.testPointerId, bubbles: true })));
  await page.mouse.up();
  assert.match(await page.locator('#chapter-position').textContent(), /^Sentence 1\//);
  await page.waitForFunction(() => /[1-9]\d* ready/.test(document.querySelector('#chapter-queue').textContent));
  await page.waitForFunction(() => document.querySelector('#chapter-track').style.getPropertyValue('--timeline-background').includes('--timeline-retained'));
  assert.match(await page.locator('#chapter-retained').textContent(), /^Retained audio: [1-9]\d*\//);
  const first = (await page.locator('#sentence-0').textContent()).trim();
  assert.ok(await page.evaluate(text => window.requests.some(item => item.text === text && item.preparation), first));
  const afterVoiceSwitch = await page.evaluate(() => {
    const voice = document.querySelector('#voice');
    voice.value = 'leokani'; voice.dispatchEvent(new Event('change', { bubbles: true }));
    return document.querySelector('#chapter-retained').textContent;
  });
  assert.match(afterVoiceSwitch, /^Retained audio: 0\//);
  await page.waitForFunction(() => document.querySelector('#voice-loading-label').textContent.includes('Loading Leokani voice'));
  await page.waitForFunction(() => /(?:[2-9]|[1-9]\d+) ready/.test(document.querySelector('#chapter-queue').textContent));
  await page.evaluate(() => {
    const voice = document.querySelector('#voice');
    voice.value = 'phonon'; voice.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await page.waitForFunction(text => window.requests.filter(item => item.text === text && item.preparation).length >= 2, first);
  await page.waitForFunction(total => document.querySelector('#chapter-queue').textContent === `${total} ready`, total);
  await page.locator('.chapter-details summary').click();
  await page.setViewportSize({ width: 320, height: 640 });
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await page.waitForFunction(() => document.querySelector('#chapter-queue').parentElement.id === 'chapter-activity' &&
    document.querySelector('#chapter-stats').parentElement.id === 'chapter-details-body' &&
    !document.querySelector('.chapter-details').open);
  assert.deepEqual(await track.boundingBox(), coldBounds, 'the compact track stays fixed as the preparation labels shrink');
  await checkLargeTextPlayer('ready');
  await page.evaluate(() => { document.documentElement.style.removeProperty('font-size'); });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.scheduled > 0);
  assert.equal(await page.evaluate(text => window.requests.filter(item => item.text === text && !item.preparation).length, first), 0);
  // The frozen output clock can queue only a prefix. The cached tail should
  // still be distinguishable from audio that has not been prepared.
  const liveTrack = await track.boundingBox();
  const livePosition = await page.locator('#chapter-position').textContent();
  const liveQueue = await page.locator('#chapter-queue').textContent();
  assert.match(liveQueue, new RegExp(`${total - 1} ready ahead`));
  await checkLargeTextPlayer('playing');
  assert.doesNotMatch(liveQueue, /to prepare/, 'fully retained audio is ready even when only a prefix can be queued');
  await page.mouse.move(liveTrack.x + liveTrack.width * (total - 0.5) / total, liveTrack.y + liveTrack.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), `TTS Ready · ${total}/${total}`);
  assert.match(await track.getAttribute('aria-valuetext'), new RegExp(`${total - 1} ready ahead`));
  if (output) {
    await mkdir(output, { recursive: true });
    await page.screenshot({ path: join(output, 'live-retained-320.png') });
  }
  await track.evaluate(el => el.addEventListener('pointerdown', event => { window.testPointerId = event.pointerId; }, { once: true }));
  await page.mouse.down();
  assert.equal(await page.locator('#chapter-preview-state').textContent(), 'TTS Ready');
  assert.match(await track.getAttribute('aria-valuetext'), new RegExp(`Seek to sentence ${total}/${total} · TTS Ready`));
  assert.match(await track.getAttribute('aria-valuetext'), new RegExp(`${total - 1} ready ahead`));
  assert.equal(await page.locator('#chapter-position').textContent(), livePosition);
  assert.equal(await page.locator('#chapter-queue').textContent(), liveQueue);
  assert.equal(await page.locator('#chapter-queue').isVisible(), true);
  assert.deepEqual(await track.boundingBox(), liveTrack);
  const preview = await page.locator('#chapter-seek-preview').boundingBox();
  const player = await page.locator('#player-footer').boundingBox();
  assert.ok(preview && preview.y >= 0 && preview.y + preview.height <= player.y + 1);
  if (output) await page.screenshot({ path: join(output, 'live-retained-seek-320.png') });
  await track.evaluate(el => el.dispatchEvent(new PointerEvent('pointercancel', { pointerId: window.testPointerId, bubbles: true })));
  await page.mouse.up();
  assert.match(await track.getAttribute('aria-valuetext'), /^Sentence 1\//);
  assert.equal(await page.locator('#chapter-seek-preview').isHidden(), true);
  assert.equal(await page.evaluate(() => window.contexts.length), 1);
  await page.mouse.move(liveTrack.x + liveTrack.width * 1.5 / total, liveTrack.y + liveTrack.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), `Queued · 2/${total}`);
  const summary = page.locator('.chapter-details summary');
  await summary.tap();
  const details = page.locator('#chapter-details-body');
  const queue = page.locator('#chapter-queue');
  const pinnedQueue = await queue.boundingBox();
  const pinnedTrack = await track.boundingBox();
  const detailsBox = await details.boundingBox();
  await details.evaluate(el => {
    window.detailsScrollFinished = false;
    el.addEventListener('scrollend', () => { window.detailsScrollFinished = true; }, { once: true });
  });
  const session = await page.context().newCDPSession(page);
  try {
    const x = Math.round(detailsBox.x + detailsBox.width / 2);
    const y = Math.floor(detailsBox.y + detailsBox.height - 8);
    await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    for (let distance = 12; distance < detailsBox.height - 12; distance += 12) {
      await session.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y: y - distance }] });
    }
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await page.waitForFunction(() => window.detailsScrollFinished && document.querySelector('#chapter-details-body').scrollTop > 0);
  } finally {
    await session.detach();
  }
  assert.deepEqual(await queue.boundingBox(), pinnedQueue);
  assert.deepEqual(await track.boundingBox(), pinnedTrack);
  assert.equal(await queue.textContent(), liveQueue);
  assert.equal(await page.locator('#chapter-position').textContent(), livePosition);
  if (output) await page.screenshot({ path: join(output, 'live-details-scrolled-320.png') });
  await summary.tap();
  assert.equal(await page.locator('.chapter-details').evaluate(el => el.open), false);
  console.log('PASS touch scrolling chapter details preserves the playhead, live queue, and track');
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  assert.match(await track.getAttribute('aria-valuetext'), new RegExp(`${total - 1} ready ahead`));
  await checkLargeTextPlayer('paused');
  console.log('PASS preparation, playback and pause preserve the visible large-text queue and player at 481px and 768px');
  await stopPlayback(page);
  await page.locator('#reader-options > summary').click();
  await page.locator('#word-mode').check();
  await page.locator('#reader-options > summary').click();
  await page.waitForFunction(() => window.releaseAlignment);
  await page.locator('.chapter-details summary').click();
  assert.equal(await page.locator('#chapter-queue').textContent(), `${total} ready`);
  assert.equal(await page.locator('#chapter-aligned').isHidden(), true);
  assert.equal(await page.evaluate(() => window.contexts.length), 1, 'preparation never starts an audio context');
  await page.evaluate(() => window.releaseAlignment());
  const stt = `STT: ${total}/${total} (100%)`;
  await page.waitForFunction(label => document.querySelector('#chapter-aligned').textContent === label, stt);
  assert.equal(await page.locator('#chapter-aligned').isVisible(), true);
  await page.locator('.chapter-details summary').click();
  assert.equal(await page.locator('#chapter-aligned').isHidden(), true);
  await page.setViewportSize({ width: 768, height: 640 });
  await page.locator('#chapter-aligned').waitFor({ state: 'visible' });
  assert.equal(await page.locator('#chapter-aligned').textContent(), stt);
  assert.equal(await page.locator('#chapter-tts').textContent(), `TTS: ${total}/${total} (100%)`);
  assert.equal(await page.locator('.chapter-details').evaluate(el => el.open), false);
  await page.setViewportSize({ width: 320, height: 640 });
  await page.locator('#chapter-aligned').waitFor({ state: 'hidden' });
  await page.locator('.chapter-details summary').click();
  const alignedTrack = await track.boundingBox();
  const tail = { x: alignedTrack.x + alignedTrack.width * (total - 0.5) / total, y: alignedTrack.y + alignedTrack.height / 2 };
  await page.mouse.move(tail.x, tail.y);
  assert.equal(await page.locator('#chapter-hover').textContent(), `ASR Ready · ${total}/${total}`);
  const current = Number(await track.inputValue());
  await page.mouse.move(alignedTrack.x + alignedTrack.width * (current - 0.5) / total, tail.y);
  assert.equal(await page.locator('#chapter-hover').textContent(), `ASR Ready · ${current}/${total}`);
  assert.equal(await track.inputValue(), String(current));
  assert.equal(await page.evaluate(() => window.contexts.length), 1);
  assert.match(await track.evaluate(el => el.style.getPropertyValue('--timeline-background')), /--timeline-aligned/);
  if (output) await page.screenshot({ path: join(output, 'stopped-alignment-320.png') });
  const alignedBeforePlay = await page.evaluate(() => [...window.alignments]);
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts.at(-1)?.scheduled > 1);
  assert.equal(await page.locator('#chapter-aligned').textContent(), stt);
  const playingTrack = await track.boundingBox();
  await page.mouse.click(playingTrack.x + playingTrack.width * (total - 0.5) / total, playingTrack.y + playingTrack.height / 2);
  await page.waitForFunction(last => document.querySelector('#chapter-position').textContent.startsWith(`Sentence ${last}/${last}`), total);
  await page.waitForFunction(() => window.contexts.length === 3 && window.contexts.at(-1).scheduled > 0);
  assert.equal(await page.locator('#chapter-aligned').textContent(), stt);
  const extraAlignment = (await page.evaluate(() => window.alignments)).slice(alignedBeforePlay.length);
  assert.deepEqual(extraAlignment.filter(text => alignedBeforePlay.includes(text)), [], 'Play and seek reuse the chapter’s cached alignment');
  await stopPlayback(page);
  await page.locator('#reader-options > summary').click();
  await page.locator('#word-mode').uncheck();
  await page.locator('#reader-options > summary').click();
  assert.equal(await page.locator('#chapter-aligned').isHidden(), true);
  await page.locator('#chapter').selectOption('1');
  await page.waitForFunction(() => /[1-9]\d* ready/.test(document.querySelector('#chapter-queue').textContent));
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  console.log(`PASS retained playback tail, live queue, ${total - 1} ready ahead, held seek cancellation, pause and chapter change`);
  console.log(`PASS ${stt} before playback, aligned seek state, and exact audio timing reuse on Play and seek`);
  await page.evaluate(() => {
    window.clearPreparedCache();
    window.preparationFrames = 180000;
  });
  await page.locator('#chapter').selectOption('0');
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '11 ready · 2 prepared earlier');
  assert.equal(await page.locator('#chapter-retained').textContent(), 'Retained audio: 11/13');
  assert.equal(await page.locator('#chapter-tts').textContent(), 'TTS: 11/13 (85%)');
  assert.equal(await page.evaluate(() => window.preparedCacheBytes()), 7_920_000);
  const limitedTrack = await track.boundingBox();
  await page.mouse.move(limitedTrack.x + limitedTrack.width * 10.5 / total, limitedTrack.y + limitedTrack.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'Prepared earlier · 11/13');
  assert.match(await track.evaluate(el => el.style.getPropertyValue('--timeline-background')), /--timeline-prepared-earlier/);
  if (output) await page.screenshot({ path: join(output, 'rolling-preparation-320.png') });
  await page.mouse.move(limitedTrack.x + limitedTrack.width * (total - 0.5) / total, limitedTrack.y + limitedTrack.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'TTS Ready · 13/13');
  const evictedText = await page.locator('#sentence-10').textContent();
  const retainedText = await page.locator('#sentence-12').textContent();
  const requestCount = await page.evaluate(() => window.requests.length);
  await page.evaluate(text => { window.holdPlaybackText = text; }, evictedText);
  await page.mouse.click(limitedTrack.x + limitedTrack.width * 10.5 / total, limitedTrack.y + limitedTrack.height / 2);
  await page.waitForFunction(() => window.releasePlayback && window.contexts.length === 4);
  const wait = page.locator('#playback-wait');
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  assert.equal(await wait.textContent(), '');
  assert.equal(await page.evaluate(() => window.contexts.at(-1).scheduled), 0);
  await page.evaluate(() => { window.contexts.at(-1).currentTime = 1.1; });
  await page.waitForTimeout(300);
  assert.equal(await wait.textContent(), '', 'give the first buffer time to prepare');
  await page.evaluate(() => { window.contexts.at(-1).currentTime = 2.25; });
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === 'Waiting for audio', null, { timeout: 3000 });
  assert.equal(await wait.isVisible(), true);
  assert.match(await track.getAttribute('aria-valuetext'), /Sentence 11\/13 · 77%.*preparing 11.*Waiting for audio/);
  assert.match(await page.locator('#chapter-queue').textContent(), /0 queued · 1 ready ahead.*preparing 11/);
  assert.equal(await page.locator('#chapter-prepared-earlier').textContent(), 'Prepared earlier: 1');
  assert.match(await track.getAttribute('aria-valuetext'), /1 prepared earlier/);
  assert.equal(await page.locator('.transport > #reader-options > summary').isVisible(), true);
  const { bottom, limit } = await page.locator('.chapter-timeline-summary').evaluate(element => ({
    bottom: element.getBoundingClientRect().bottom,
    limit: element.closest('#chapter-timeline').getBoundingClientRect().bottom,
  }));
  assert.ok(bottom <= limit, 'the chapter progress and readiness are inside the visible timeline');
  if (output) await page.screenshot({ path: join(output, 'seek-wait-320.png') });
  await page.locator('#play').click();
  assert.equal(await wait.textContent(), '');
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === 'Waiting for audio');
  await page.evaluate(text => { window.holdPreparationText = text; window.releasePreparation = null; }, evictedText);
  await stopPlayback(page);
  await page.waitForFunction(() => window.releasePreparation);
  assert.equal(await page.locator('#play').evaluate(el => el === document.activeElement), true);
  const stoppedQueue = '1 ready · preparing 11 · 1 waiting';
  assert.equal(await page.locator('#chapter-queue').textContent(), stoppedQueue);
  assert.equal(await page.locator('#chapter-queue span').last().evaluate(label => {
    const text = document.createRange();
    text.selectNodeContents(label);
    return text.getClientRects().length;
  }), 1, 'the waiting count and label stay together at 175% text');
  assert.ok((await track.getAttribute('aria-valuetext')).includes(stoppedQueue));
  assert.equal(await page.locator('#chapter-prepared-earlier').isHidden(), true);
  assert.equal(await page.locator('#chapter-tts').textContent(), 'TTS: 11/13 (85%)');
  assert.equal(await page.locator('#chapter-position').textContent(), 'Sentence 11/13 · 77%');
  const warmDetails = await details.evaluate(body => {
    body.scrollTop = 0;
    const { top, bottom } = body.getBoundingClientRect();
    const first = body.querySelector('#chapter-remaining').getBoundingClientRect();
    const transport = document.querySelector('.transport').getBoundingClientRect();
    return { top, bottom, firstTop: first.top, firstBottom: first.bottom, transportTop: transport.top };
  });
  assert.ok(warmDetails.firstTop >= warmDetails.top && warmDetails.firstBottom <= warmDetails.bottom &&
    warmDetails.bottom <= warmDetails.transportTop, JSON.stringify(warmDetails));
  if (output) await page.screenshot({ path: join(output, 'stopped-warm-backlog-320.png') });
  await page.evaluate(text => { window.holdPlaybackText = text; window.releasePlayback = null; }, evictedText);
  await page.locator('#play').click();
  await page.waitForFunction(() => window.releasePlayback && window.contexts.length === 5);
  await page.evaluate(() => window.releasePlayback());
  await page.waitForFunction(() => window.contexts.at(-1)?.scheduled >= 2 && window.contexts.length === 5);
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === '');
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  assert.equal(await page.locator('#chapter-position').textContent(), 'Sentence 11/13 · 77%');
  assert.ok(await page.evaluate(({ text, from }) => window.requests.slice(from).some(item => item.text === text && !item.preparation),
    { text: evictedText, from: requestCount }));
  assert.equal(await page.evaluate(({ text, from }) => window.requests.slice(from).some(item => item.text === text && !item.preparation),
    { text: retainedText, from: requestCount }), false, 'seek must preserve still-retained audio');
  console.log('PASS 8 MiB cache rotation: 7,920,000 retained bytes, 11 ready, 2 prepared earlier, playback from an evicted target');
  console.log('PASS selected sentence and readiness stay visible while an evicted seek waits for first audio');
  console.log('PASS the evicted count follows the painted track as playback stops and the two sentences reenter preparation');

  await stopPlayback(page);
  for (const failedSentence of [3, 1]) {
    const failedText = await page.locator(`#sentence-${failedSentence - 1}`).textContent();
    await page.locator('#chapter').selectOption('1');
    await page.evaluate(text => {
      window.failedPreparationText = text;
      window.preparationFrames = 24000;
      window.clearPreparedCache();
    }, failedText);
    await page.locator('#chapter').selectOption('0');
    await page.waitForFunction(() => /^(12 ready · 1 could not prepare)|Preparation unavailable/.test(document.querySelector('#chapter-queue').textContent));
    assert.equal(await page.locator('#chapter-queue').textContent(), '12 ready · 1 could not prepare');
    assert.equal(await page.locator('#chapter-tts').textContent(), 'TTS: 12/13 (92%)');
    assert.equal(await page.evaluate(() => window.preparedCacheBytes()), 12 * 24_000 * 4);
    assert.match(await track.getAttribute('aria-valuetext'), /1 could not prepare/);
    const failedTrack = await track.boundingBox();
    const failedPoint = { x: failedTrack.x + failedTrack.width * (failedSentence - 0.5) / total,
      y: failedTrack.y + failedTrack.height / 2 };
    await page.mouse.move(failedPoint.x, failedPoint.y);
    assert.equal(await page.locator('#chapter-hover').textContent(), `Could not prepare · ${failedSentence}/13`);
    assert.match(await track.evaluate(el => el.style.getPropertyValue('--timeline-background')), /--timeline-unavailable/);
    if (failedSentence === 3) {
      if (output) await page.screenshot({ path: join(output, 'preparation-failed-320.png') });
      await track.evaluate(el => el.addEventListener('pointerdown', event => { window.testPointerId = event.pointerId; }, { once: true }));
      await page.mouse.down();
      assert.match(await track.getAttribute('aria-valuetext'), /Seek to sentence 3\/13 · Could not prepare/);
      await track.evaluate(el => el.dispatchEvent(new PointerEvent('pointercancel', { pointerId: window.testPointerId, bubbles: true })));
      await page.mouse.up();
      assert.equal(await track.inputValue(), '1');
    }
    const retry = page.getByRole('button', { name: 'Retry preparation' });
    assert.equal(await retry.isVisible(), true);
    const retryStart = await page.evaluate(() => ({ requests: window.requests.length, contexts: window.contexts.length }));
    await page.evaluate(() => { window.failedPreparationText = null; });
    await retry.focus();
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '13 ready');
    assert.equal(await retry.isHidden(), true);
    assert.equal(await page.locator('.chapter-details summary').evaluate(el => el === document.activeElement), true);
    assert.equal(await page.locator('#chapter-tts').textContent(), 'TTS: 13/13 (100%)');
    assert.equal(await page.evaluate(() => window.contexts.length), retryStart.contexts);
    assert.deepEqual(await page.evaluate(from => window.requests.slice(from), retryStart.requests),
      [{ text: failedText, preparation: true }]);
    console.log(`PASS sentence ${failedSentence} failed with 12 ready, and keyboard retry prepared it without regenerating cached audio`);
  }

  const chapterText = await page.locator('#content .sentence').allTextContents();
  const id = new URLSearchParams(new URL(page.url()).hash.slice(1)).get('book');
  assert.match(id, /^[a-f0-9]{64}$/);
  await page.evaluate(async id => {
    const { savePosition } = await import('/storage.js');
    await savePosition(id, 0, 2);
  }, id);
  await page.addInitScript(text => { window.holdPreparationText = text; }, chapterText[0]);
  await page.reload();
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '0 ready · preparing 3 · 12 waiting');
  assert.equal(await track.inputValue(), '3');
  assert.equal(await page.locator('#chapter-position').textContent(), 'Sentence 3/13 · 15%');
  await page.evaluate(() => window.releasePreparation());
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '11 ready · preparing 1 · 1 waiting');
  assert.match(await track.getAttribute('aria-valuetext'), /Sentence 3\/13 · 15%.*11 ready · preparing 1 · 1 waiting/);
  await page.locator('.chapter-details summary').click();
  await page.waitForFunction(() => document.querySelector('#chapter-tts').textContent === 'TTS: 11/13 (85%)');
  await page.evaluate(() => window.releasePreparation());
  await page.waitForFunction(() => document.querySelector('#chapter-tts').textContent === 'TTS: 13/13 (100%)');
  assert.equal(await page.locator('#chapter-queue').textContent(), '11 ready');
  assert.equal(await page.locator('#chapter-retained').textContent(), 'Retained audio: 13/13');
  assert.equal(await track.inputValue(), '3');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.evaluate(() => window.contexts.length), 0);
  assert.deepEqual(await page.evaluate(() => window.requests.map(({ text }) => text)), [...chapterText.slice(2), ...chapterText.slice(0, 2)]);
  if (output) await page.screenshot({ path: join(output, 'saved-position-prepared-320.png') });
  console.log('PASS saved sentence 3 at 15%: 11 ready from here, 13/13 TTS after preparing earlier sentences, no playback');

  await page.addInitScript(() => { window.preparationFrames = 180000; });
  await page.reload();
  await page.waitForFunction(() => window.releasePreparation);
  await page.evaluate(() => window.releasePreparation());
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '11 ready · preparing 1 · 1 waiting');
  await page.evaluate(() => window.releasePreparation());
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '11 ready · 2 not prepared · Audio cache full');
  assert.equal(await page.locator('#chapter-retained').textContent(), 'Retained audio: 11/13');
  assert.equal(await page.evaluate(() => window.preparedCacheBytes()), 7_920_000);
  assert.equal(await track.inputValue(), '3');
  assert.equal(await page.evaluate(() => window.contexts.length), 0);
  if (output) await page.screenshot({ path: join(output, 'saved-position-cache-full-320.png') });
  console.log('PASS saved-position cache full: 11 upcoming sentences retained, 2 earlier sentences waiting for space');

  await page.addInitScript(text => { window.oversizedPreparationText = text; }, chapterText[2]);
  await page.reload();
  await page.waitForFunction(() => window.releasePreparation);
  await page.evaluate(() => window.releasePreparation());
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '10 ready · 1 too large to cache · preparing 1 · 1 waiting');
  await page.evaluate(() => window.releasePreparation());
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '10 ready · 1 too large to cache');
  await page.locator('.chapter-details summary').click();
  await page.waitForFunction(() => document.querySelector('#chapter-tts').textContent === 'TTS: 12/13 (92%)');
  assert.equal(await page.locator('#chapter-retained').textContent(), 'Retained audio: 12/13');
  assert.equal(await page.getByRole('button', { name: 'Retry preparation' }).isHidden(), true);
  assert.equal(await track.inputValue(), '3');
  assert.equal(await page.evaluate(() => window.contexts.length), 0);
  const oversizedTrack = await track.boundingBox();
  await page.mouse.move(oversizedTrack.x + oversizedTrack.width * 2.5 / total, oversizedTrack.y + oversizedTrack.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'Too large to cache · 3/13');
  assert.equal(await page.locator('#chapter-remaining').textContent(), 'Chapter left: at least 1m 37s');
  assert.match(await page.locator('#chapter-eta').textContent(), /at least 1m 37s/);
  await track.evaluate(el => el.addEventListener('pointerdown', event => { window.testOversizedPointer = event.pointerId; }, { once: true }));
  await page.mouse.down();
  assert.match(await page.locator('#chapter-seek-preview').textContent(), /at least 1m 37s/);
  assert.match(await track.getAttribute('aria-valuetext'), /After seek.*at least 1m 37s.*Sentence 3\/13 · 15%/);
  if (output) await page.screenshot({ path: join(output, 'saved-position-oversized-held-320.png') });
  await page.mouse.move(oversizedTrack.x + oversizedTrack.width * 3.5 / total, oversizedTrack.y + oversizedTrack.height / 2);
  assert.match(await page.locator('#chapter-seek-preview').textContent(), /~(?:\d)/);
  assert.match(await track.getAttribute('aria-valuetext'), /After seek.*~\d.*Current.*at least 1m 37s/);
  await track.evaluate(el => el.dispatchEvent(new PointerEvent('pointercancel', { pointerId: window.testOversizedPointer, bubbles: true })));
  await page.mouse.up();
  assert.equal(await track.inputValue(), '3');
  await page.locator('#reader-options > summary').click();
  await choosePlaybackRate(page, 2);
  await page.locator('#reader-options > summary').click();
  assert.equal(await page.locator('#chapter-remaining').textContent(), 'Chapter left: at least 48s');
  if (output) await page.screenshot({ path: join(output, 'saved-position-oversized-320.png') });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts.at(-1)?.scheduled > 0);
  assert.ok(await page.evaluate(text => window.requests.some(item => item.text === text && !item.preparation), chapterText[2]));
  assert.equal(await page.locator('#chapter-position').textContent(), 'Sentence 3/13 · 15%');
  console.log('PASS oversized saved sentence: 12 prepared, minimum includes ready audio and scales from 97s to 48s, seeking past it removes the bound, Play streams the selected sentence');

  oversizedWorkerText = chapterText[2];
  const workersBefore = voiceWorkerStarts;
  await page.evaluate(() => localStorage.setItem('narrator-web-voice', 'leokani'));
  await page.reload();
  await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '10 ready · 1 too large to cache');
  assert.equal(await page.locator('#chapter-retained').textContent(), 'Retained audio: 12/13');
  assert.equal(await page.locator('#chapter-position').textContent(), 'Sentence 3/13 · 15%');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(voiceWorkerStarts - workersBefore, 2, 'preparation starts a fresh worker after cancelling the oversized sentence');
  console.log('PASS worker voice replaces the cancelled oversized job and prepares the 12 other sentences');
} finally { await browser.close(); }
