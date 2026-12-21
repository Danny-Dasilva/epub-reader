import { choosePlaybackRate, stopPlayback, usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { mkdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const output = process.env.NARRATOR_RUN_OUT ?? join(root, '../../benchmarks/results/web-timeline');
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 800, height: 700 } });
  await usePhonon(page);
  await page.addInitScript(() => {
    window.contexts = [];
    window.mediaActions = {};
    window.fakeMediaSession = { metadata: null, playbackState: 'none', setActionHandler(action, handler) {
      window.mediaActions[action] = handler;
    } };
    Object.defineProperty(navigator, 'mediaSession', { value: window.fakeMediaSession });
    window.MediaMetadata = class { constructor(values) { Object.assign(this, values); } };
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.scheduled = 0; this.gains = []; this.starts = []; window.contexts.push(this); }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createGain() { const node = { gain: { value: 1, setValueAtTime() {}, cancelScheduledValues() {} }, connect(target) { this.target = target; }, disconnect() {} }; this.gains.push(node); return node; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { const owner = this; return { playbackRate: { value: 1 }, connect() {}, stop() {}, start(time) { owner.scheduled++; owner.starts.push(time); } }; }
    };
  });
  await page.route('https://reader.example/vendor/phonon-tts/index.js', route => route.fulfill({
    contentType: 'text/javascript', body: `export class PhononTTS {
      static async load() { return { sampleRate: 24000, stream(_text, options = {}) {
        return { cancel() {}, async *[Symbol.asyncIterator]() {
          if (options.preparation) {
            if (!options.signal.aborted) await new Promise(resolve => options.signal.addEventListener('abort', resolve, { once: true }));
            return;
          }
          if (window.holdSentenceText === _text) {
            window.holdSentenceText = null;
            await new Promise(resolve => { window.releaseHeldSentence = resolve; });
          }
          if (window.longSentenceText === _text) {
            window.longSentenceText = null;
            yield new Float32Array(24_000 * 88);
            await new Promise(resolve => { window.releaseLongSentence = resolve; });
            yield new Float32Array(24_000 * 41);
            return;
          }
          yield new Float32Array(24000);
          if (window.holdFirstSentence) {
            window.holdFirstSentence = false;
            await new Promise(resolve => { window.releaseFirstSentence = resolve; });
            yield new Float32Array(24000);
          } else if (window.holdNextSentence) {
            window.holdNextSentence = false;
            await new Promise(resolve => { window.releaseNextSentence = resolve; });
            yield new Float32Array(24000);
          }
        } };
      } }; }
    }`,
  }));
  await page.route('https://reader.example/alignment-service.js', route => route.fulfill({
    contentType: 'text/javascript', body: `export class WordAlignmentClient {
      async prepare() {} async align() { return [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 100 }]; } close() {}
    }`,
  }));
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/vendor/phonon-tts/index.js' || path === '/alignment-service.js') return route.fallback();
    if (path === '/sentence-audio-cache.js') {
      const source = await readFile(join(root, 'sentence-audio-cache.js'), 'utf8');
      return route.fulfill({ status: 200, contentType: 'text/javascript', body: source + `
        const admitPreparedAudio = SentenceAudioCache.prototype.admit;
        SentenceAudioCache.prototype.admit = function(key, ...args) {
          if (key.endsWith('\\0Chapter 1.')) return 'full';
          return admitPreparedAudio.call(this, key, ...args);
        };
      ` });
    }
    const file = path === '/' ? 'index.html' : path.slice(1);
    if (file.includes('..')) return route.abort();
    try {
      const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
      return route.fulfill({ status: 200, contentType, body: await readFile(join(root, file)) });
    } catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  assert.equal(await page.locator('#skip-back').isDisabled(), true);
  assert.equal(await page.locator('#skip-forward').isDisabled(), true);
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  assert.equal(await page.locator('#background-playback').isChecked(), false);
  assert.equal(await page.evaluate(() => window.fakeMediaSession.metadata), null);
  await page.locator('#reader-options').evaluate(el => { el.open = true; });
  await page.locator('#background-playback').check();
  await page.locator('#reader-options').evaluate(el => { el.open = false; });
  assert.equal(await page.evaluate(() => window.fakeMediaSession.metadata.title), await page.locator('#chapter option:checked').textContent());
  assert.equal(await page.evaluate(() => window.fakeMediaSession.playbackState), 'none');
  assert.equal(await page.locator('#chapter-timeline').isVisible(), true);
  const initialTotal = Number(await page.locator('#chapter-track').getAttribute('max'));
  assert.equal(initialTotal, 13);
  assert.equal(await page.locator('.chapter-details').evaluate(el => el.open), false);
  assert.match(await page.locator('#chapter-eta').textContent(), /^Book left ~/);
  assert.equal(await page.locator('#chapter-eta').isVisible(), true);
  assert.equal(await page.locator('#chapter-track').getAttribute('aria-describedby'), 'chapter-eta');
  assert.equal(await page.locator('#sentence-0').textContent(), 'Chapter 1.');
  assert.equal(await page.locator('#content h1 #sentence-1').textContent(), 'Chapter 1: The Beginning');
  assert.equal(await page.locator('#chapter-tts').isVisible(), true);
  await page.waitForFunction(total => document.querySelector('#chapter-tts').textContent === `TTS: 0/${total} (0%)`, initialTotal);
  assert.equal(await page.locator('#chapter-generated').textContent(), `Prepared in this playback: 0/${initialTotal}`);
  assert.equal(await page.locator('#chapter-retained').textContent(), `Retained audio: 0/${initialTotal}`);
  assert.equal(await page.locator('#chapter-aligned').isHidden(), true);
  assert.match(await page.locator('#chapter-remaining').textContent(), /rough/);
  assert.match(await page.locator('#narration-remaining').textContent(), /rough/);
  assert.match(await page.locator('#chapter-time').textContent(), /^Chapter time: ~0:00 \/ ~/);
  assert.match(await page.locator('#reading-pace').textContent(), /^Estimated pace: 12\.0 sentences\/min$/);
  assert.equal(await page.locator('#estimated-finish').isHidden(), true);
  assert.equal(await page.locator('#chapter-passed').textContent(), `Passed: 0/${initialTotal} (0%)`);
  await page.evaluate(() => { window.holdFirstSentence = true; });
  await page.locator('#play').click();
  assert.equal(await page.evaluate(() => window.fakeMediaSession.playbackState), 'playing');
  await page.waitForFunction(() => window.contexts[0]?.scheduled > 0);
  assert.equal(await page.locator('#estimated-finish').isHidden(), true);
  await page.waitForFunction(() => window.releaseFirstSentence);
  assert.equal(await page.locator('#chapter-queue').textContent(), '0 queued · 0 ready ahead · 12 to prepare · preparing 1');
  assert.equal(await page.locator('#chapter-generated').textContent(), `Prepared in this playback: 0/${initialTotal}`);
  assert.equal(await page.locator('#chapter-tts').textContent(), 'TTS: 0/13 (0%)', 'a queued prefix has not completed or started');
  await page.setViewportSize({ width: 320, height: 640 });
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await mkdir(output, { recursive: true });
  const startupTrack = page.locator('#chapter-track');
  const startupBounds = await startupTrack.boundingBox();
  const startupSummary = await page.locator('#chapter-position').textContent();
  await page.mouse.move(startupBounds.x + startupBounds.width / (2 * initialTotal), startupBounds.y + startupBounds.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'Partly sent · 1/13');
  await startupTrack.evaluate(el => el.addEventListener('pointerdown', event => { window.startupPointerId = event.pointerId; }, { once: true }));
  await page.mouse.down();
  assert.equal(await page.locator('#chapter-preview-state').textContent(), 'Partly sent');
  assert.match(await startupTrack.getAttribute('aria-valuetext'), /Seek to sentence 1\/13 · Partly sent/);
  await page.screenshot({ path: join(output, 'startup-current-partly-sent-320.png') });
  await page.evaluate(() => { window.holdNextSentence = true; window.releaseFirstSentence(); });
  await page.waitForFunction(() => window.releaseNextSentence);
  assert.equal(await page.locator('#chapter-queue').textContent(), '0 queued · 0 ready ahead · 1 sent ahead · 11 to prepare · preparing 2');
  assert.equal(await page.locator('#chapter-preview-state').textContent(), 'Queued');
  assert.match(await startupTrack.getAttribute('aria-valuetext'), /Seek to sentence 1\/13 · Queued/);
  assert.equal(await page.locator('#chapter-position').textContent(), startupSummary);
  await page.screenshot({ path: join(output, 'startup-current-queued-320.png') });
  await startupTrack.evaluate(el => el.dispatchEvent(new PointerEvent('pointercancel', { pointerId: window.startupPointerId, bubbles: true })));
  await page.mouse.up();
  assert.equal(await startupTrack.inputValue(), '1');
  assert.equal(await page.evaluate(() => window.contexts.length), 1);
  console.log('PASS the selected sentence moves from Partly sent to Queued before presentation without changing the playhead or ahead counts');
  assert.match(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /0 queued · 0 ready ahead · 1 sent ahead · 11 to prepare/);
  const compactCoverage = page.locator('#chapter-tts-compact');
  assert.equal(await compactCoverage.isVisible(), true);
  assert.equal(await compactCoverage.textContent(), 'TTS 1/13');
  const partialQueue = await page.locator('#chapter-queue').boundingBox();
  const coverageBounds = await compactCoverage.boundingBox();
  const partialTimeline = await page.locator('#chapter-timeline').boundingBox();
  assert.ok(partialQueue && partialTimeline && coverageBounds &&
    (partialQueue.x + partialQueue.width <= coverageBounds.x || partialQueue.y + partialQueue.height <= coverageBounds.y) &&
    coverageBounds.x + coverageBounds.width <= 320 && coverageBounds.y + coverageBounds.height <= partialTimeline.y + partialTimeline.height &&
    partialQueue.y + partialQueue.height <= partialTimeline.y + partialTimeline.height,
    JSON.stringify({ partialQueue, partialTimeline, coverageBounds }));
  await page.screenshot({ path: join(output, 'partial-queue-320.png') });
  const partialTrack = page.locator('#chapter-track');
  const partialBounds = await partialTrack.boundingBox();
  await page.mouse.move(partialBounds.x + partialBounds.width * 1.5 / initialTotal, partialBounds.y + partialBounds.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'Partly sent · 2/13');
  await partialTrack.evaluate(el => el.addEventListener('pointerdown', event => { window.partialPointerId = event.pointerId; }, { once: true }));
  await page.mouse.down();
  assert.match(await partialTrack.getAttribute('aria-valuetext'), /Seek to sentence 2\/13 · Partly sent/);
  assert.match(await partialTrack.getAttribute('aria-valuetext'), /Sentence 1\/13 · 0%.*1 sent ahead/);
  assert.match(await partialTrack.getAttribute('aria-valuetext'), /TTS: 1\/13 \(8%\)/);
  assert.equal(await compactCoverage.textContent(), 'TTS 1/13');
  await page.screenshot({ path: join(output, 'partial-queue-held-320.png') });
  await partialTrack.evaluate(el => el.dispatchEvent(new PointerEvent('pointercancel', { pointerId: window.partialPointerId, bubbles: true })));
  await page.mouse.up();
  assert.equal(await partialTrack.inputValue(), '1');
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  await page.setViewportSize({ width: 800, height: 700 });
  assert.equal(await compactCoverage.isHidden(), true);
  assert.equal(await page.locator('#chapter-tts').textContent(), 'TTS: 1/13 (8%)', 'inline coverage updates while details are closed');
  assert.equal(await page.locator('.chapter-details').evaluate(el => el.open), false);
  await page.locator('.chapter-details > summary').click();
  assert.equal(await page.locator('#estimated-finish').isVisible(), true);
  assert.match(await page.locator('#chapter-queue').textContent(), /preparing 2/);
  assert.match(await page.locator('#chapter-track').evaluate(el => el.style.getPropertyValue('--timeline-background')), /--timeline-partly-sent/);
  await page.evaluate(() => window.releaseNextSentence());
  await page.waitForFunction(() => /[1-9]\d* queued/.test(document.querySelector('#chapter-queue').textContent));
  await page.waitForFunction(() => document.querySelector('.sentence.audio-queued:not(.selected)'));
  await page.waitForFunction(() => {
    const queued = document.querySelector('.sentence.audio-queued:not(.selected)');
    return queued && getComputedStyle(queued).backgroundColor === 'rgba(249, 115, 22, 0.16)';
  });
  await page.waitForFunction(() => /Prepared in this playback: [1-9]/.test(document.querySelector('#chapter-generated').textContent));
  await page.waitForFunction(() => /Retained audio: [1-9]/.test(document.querySelector('#chapter-retained').textContent));
  assert.equal(await page.locator('#chapter-aligned').isHidden(), true);
  assert.doesNotMatch(await page.locator('#chapter-queue').textContent(), /preparing 1(?:\D|$)/);
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  assert.equal(await page.locator('#estimated-finish').isHidden(), true);
  await page.waitForFunction(() => Number(document.querySelector('#chapter-generated').textContent.match(/playback: (\d+)/)?.[1]) >= 8);
  assert.equal(await page.evaluate(() => window.contexts[0].currentTime), 0);
  assert.match(await page.locator('#chapter-queue').textContent(), /[1-9]\d* queued/);
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  assert.equal(await page.locator('#estimated-finish').isVisible(), true);
  assert.match(await page.locator('#chapter-track').evaluate(el => el.style.getPropertyValue('--timeline-background')), /--timeline-queued/);
  assert.match(await startupTrack.evaluate(el => el.style.getPropertyValue('--timeline-fill-background')), /--timeline-queued-fill/);
  const [queueFill, readyFill, queueEdge] = await startupTrack.evaluate(el => {
    const style = getComputedStyle(el);
    return ['--timeline-queued-fill', '--timeline-retained-fill', '--timeline-queued']
      .map(property => style.getPropertyValue(property).trim());
  });
  assert.equal(queueFill, readyFill);
  assert.notEqual(queueFill, queueEdge);
  const currentBounds = await startupTrack.boundingBox();
  await page.mouse.move(currentBounds.x + currentBounds.width / (2 * initialTotal), currentBounds.y + currentBounds.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'Queued · 1/13');
  await page.evaluate(() => { window.contexts[0].currentTime = 0.1; });
  await page.waitForFunction(() => document.querySelector('#sentence-0.selected.audio-active'));
  assert.equal(await page.locator('#chapter-hover').textContent(), 'Current · 1/13');
  await page.mouse.move(0, 0);
  const initial = Number((await page.locator('.sentence.selected').getAttribute('id')).slice('sentence-'.length));
  await page.evaluate(() => { window.contexts[0].currentTime = 1.3; });
  await page.waitForFunction(() => document.querySelector('#chapter-time').textContent.includes('~0:01'));
  assert.equal(Number((await page.locator('.sentence.selected').getAttribute('id')).slice('sentence-'.length)), initial,
    'chapter clock advances within the same sentence');
  const playerSpeed = page.locator('#playback-rate');
  await playerSpeed.focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Home');
  await page.keyboard.press('Enter');
  assert.equal(await playerSpeed.textContent(), '2×');
  assert.equal(await page.locator('#reader-options').evaluate(el => el.open), false);
  assert.match(await page.locator('#chapter-time').textContent(), /^Chapter time: ~0:01 \/ ~/);
  assert.equal(await page.evaluate(() => window.contexts.length), 1);
  await page.evaluate(() => { window.contexts[0].currentTime = 1.7; });
  await page.waitForFunction(index => document.querySelector(`#sentence-${index + 1}.selected`), initial);
  assert.match(await page.locator('#chapter-time').textContent(), /^Chapter time: ~0:01 \/ ~/);
  await choosePlaybackRate(page, 1);
  await playerSpeed.blur();
  assert.match(await page.locator('#chapter-time').textContent(), /^Chapter time: ~0:01 \/ ~/);
  await page.evaluate(() => { window.contexts[0].currentTime = 2.1; });
  await page.waitForFunction(index => document.querySelector(`#sentence-${index + 1}.selected`), initial);
  await page.waitForFunction(() => document.querySelector('#sentence-0.audio-played'));
  assert.deepEqual(await page.locator('#sentence-0').evaluate(el => ({ opacity: getComputedStyle(el).opacity,
    color: getComputedStyle(el).color })), { opacity: '1', color: 'rgb(163, 163, 163)' });
  assert.match(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /^Sentence 2\/13/);
  assert.equal(await page.locator('#chapter-passed').textContent(), 'Passed: 1/13 (8%)');
  assert.match(await page.locator('#book-position').textContent(), /Book: [0-9.]+%/);
  await page.waitForFunction(() => document.querySelector('#chapter-retained').textContent === 'Retained audio: 12/13');
  await page.locator('#play').click();
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  const pausedTrack = page.locator('#chapter-track');
  const pausedPosition = await page.locator('#chapter-position').textContent();
  const pausedQueue = await page.locator('#chapter-queue').textContent();
  const pausedBounds = await pausedTrack.boundingBox();
  await page.mouse.move(pausedBounds.x + pausedBounds.width * 1.5 / initialTotal, pausedBounds.y + pausedBounds.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'TTS Ready · 2/13');
  await page.mouse.down();
  assert.equal(await page.locator('#chapter-preview-state').textContent(), 'TTS Ready');
  assert.match(await pausedTrack.getAttribute('aria-valuetext'), /Seek to sentence 2\/13 · TTS Ready/);
  assert.equal(await page.locator('#chapter-position').textContent(), pausedPosition);
  assert.equal(await page.locator('#chapter-queue').textContent(), pausedQueue);
  await page.screenshot({ path: join(output, 'paused-current-ready.png') });
  await page.keyboard.press('Escape');
  await page.mouse.up();
  assert.equal(await page.locator('#chapter-seek-preview').isHidden(), true);
  assert.equal(await pausedTrack.inputValue(), '2');
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0].state === 'running');
  const resumedBounds = await pausedTrack.boundingBox();
  await page.mouse.move(resumedBounds.x + resumedBounds.width * 1.5 / initialTotal, resumedBounds.y + resumedBounds.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), 'Current · 2/13');
  console.log('PASS the paused current sentence shows retained audio in hover and held seek without changing position or queue');
  await stopPlayback(page);
  assert.equal(await page.locator('.sentence.audio-active').count(), 0);
  assert.equal(await page.locator('#sentence-0.audio-played').count(), 1);
  assert.equal(await page.locator('#chapter-retained').textContent(), 'Retained audio: 12/13');
  assert.equal(await page.locator('#chapter-tts').textContent(), 'TTS: 13/13 (100%)', 'the played sentence still counts without its cache entry');
  assert.match(await page.locator('#chapter-generated').textContent(), /Prepared in this playback: [1-9]/);
  const generatedBeforeNavigation = await page.locator('#chapter-generated').textContent();
  await page.locator('#chapter').selectOption('1');
  assert.equal(await page.evaluate(() => window.fakeMediaSession.metadata.title), await page.locator('#chapter option:checked').textContent());
  assert.match(await page.locator('#chapter-generated').textContent(), /Prepared in this playback: [1-9]\d*\//);
  await page.locator('#chapter').selectOption('0');
  assert.equal(await page.locator('#chapter-generated').textContent(), generatedBeforeNavigation);
  assert.equal(await page.locator('#sentence-0.audio-played').count(), 1, 'played state survives chapter rerender');
  assert.equal(await page.locator('#previous-chapter').isDisabled(), true);
  await page.locator('#next-chapter').click();
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  await page.locator('#previous-chapter').click();
  assert.equal(await page.locator('#chapter').inputValue(), '0');
  await page.locator('#reader-options > summary').click();
  await page.locator('#word-mode').check();
  await page.locator('#reader-options > summary').click();
  await page.locator('#play').click();
  assert.equal(await page.locator('#sentence-0.audio-played').count(), 0, 'a new session clears prior played state');
  await page.waitForFunction(() => /[1-9]\d* queued/.test(document.querySelector('#chapter-queue').textContent));
  await page.waitForFunction(() => Number(document.querySelector('#chapter-aligned').textContent.match(/^STT: (\d+)/)?.[1]) >= 2);
  await page.screenshot({ path: join(output, 'queued.png') });
  const gradient = await page.locator('#chapter-track').evaluate(el => el.style.getPropertyValue('--timeline-background'));
  assert.match(gradient, /--timeline-aligned/);
  const hoverTrack = page.locator('#chapter-track');
  const hoverRect = await hoverTrack.boundingBox();
  const hoverTotal = Number(await hoverTrack.getAttribute('max'));
  const beforeHover = await hoverTrack.inputValue();
  const beforeHoverDescription = await hoverTrack.getAttribute('aria-valuetext');
  await page.mouse.move(hoverRect.x + hoverRect.width * (Number(beforeHover) - 0.5) / hoverTotal, hoverRect.y + hoverRect.height / 2);
  assert.equal(await page.locator('#chapter-hover').textContent(), `Queued, ASR Ready · ${beforeHover}/${hoverTotal}`);
  await page.mouse.move(hoverRect.x + hoverRect.width * 1.5 / hoverTotal, hoverRect.y + hoverRect.height / 2);
  await page.waitForFunction(() => !document.querySelector('#chapter-hover').hidden);
  const hoverLabel = page.locator('#chapter-hover');
  const alignedKey = page.locator('.timeline-key span', { hasText: 'ASR Ready' }).locator('i');
  const hoverDot = () => hoverLabel.evaluate(el => getComputedStyle(el, '::before').backgroundColor);
  const alignedSwatch = () => alignedKey.evaluate(el => getComputedStyle(el).backgroundColor);
  assert.match(await hoverLabel.textContent(), /^Queued, ASR Ready · 2\//);
  assert.equal(await hoverDot(), 'rgb(83, 168, 134)');
  assert.equal(await alignedSwatch(), await hoverDot());
  await page.screenshot({ path: join(output, 'hover.png') });
  await page.locator('#content').evaluate(el => el.focus({ preventScroll: true }));
  for (const readingTheme of ['sepia', 'light']) {
    await page.keyboard.press('t');
    assert.equal(await page.locator('#theme').inputValue(), readingTheme);
    assert.equal(await hoverDot(), 'rgb(33, 118, 77)');
    assert.equal(await alignedSwatch(), await hoverDot());
    assert.equal(await page.locator('#play').textContent(), 'Pause');
    assert.equal(await hoverTrack.evaluate(el => el.style.getPropertyValue('--timeline-background')), gradient);
    if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(output, `hover-${readingTheme}.png`) });
  }
  await page.keyboard.press('t');
  assert.equal(await hoverDot(), 'rgb(83, 168, 134)');
  for (const fraction of [0.001, 0.999]) {
    await page.mouse.move(hoverRect.x + hoverRect.width * fraction, hoverRect.y + hoverRect.height / 2);
    const tooltip = await page.locator('#chapter-hover').boundingBox();
    assert.ok(tooltip.x >= hoverRect.x && tooltip.x + tooltip.width <= hoverRect.x + hoverRect.width,
      'hover tooltip stays within the track at either edge');
  }
  assert.equal(await hoverTrack.inputValue(), beforeHover);
  assert.equal(await hoverTrack.getAttribute('aria-valuetext'), beforeHoverDescription);
  await page.mouse.move(hoverRect.x, hoverRect.y - 20);
  assert.equal(await page.locator('#chapter-hover').isHidden(), true);
  await hoverTrack.evaluate(el => el.dispatchEvent(new PointerEvent('pointermove', { pointerType: 'touch', clientX: 20, bubbles: true })));
  assert.equal(await page.locator('#chapter-hover').isHidden(), true);
  await page.setViewportSize({ width: 320, height: 640 });
  const oldFontSize = await page.evaluate(() => {
    const style = document.documentElement.style;
    const previous = style.fontSize;
    style.fontSize = '175%';
    return previous;
  });
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const narrowTrack = await hoverTrack.boundingBox();
  const footer = page.locator('#player-footer');
  const portraitFooter = await footer.boundingBox();
  for (const fraction of [0.005, 0.995]) {
    await page.mouse.move(narrowTrack.x + narrowTrack.width * fraction, narrowTrack.y + narrowTrack.height / 2);
    const tooltip = await hoverLabel.boundingBox();
    assert.ok(tooltip && tooltip.x >= narrowTrack.x && tooltip.x + tooltip.width <= narrowTrack.x + narrowTrack.width + 0.1,
      'hover tooltip stays within a narrow track');
    assert.ok(tooltip.y + tooltip.height <= portraitFooter.y,
      'large-text hover leaves the queue and rail visible');
  }
  await page.setViewportSize({ width: 640, height: 210 });
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await hoverTrack.evaluate(el => {
    const rect = el.getBoundingClientRect();
    el.dispatchEvent(new PointerEvent('pointermove', {
      pointerType: 'pen', clientX: rect.left + rect.width / 2, bubbles: true,
    }));
  });
  const landscapeTooltip = await hoverLabel.boundingBox();
  const landscapeFooter = await footer.boundingBox();
  assert.ok(landscapeTooltip && landscapeTooltip.x + landscapeTooltip.width <= landscapeFooter.x,
    'a stylus hover leaves the side player and chapter rail visible');
  assert.equal(await hoverTrack.inputValue(), beforeHover);
  await page.setViewportSize({ width: 320, height: 640 });
  await page.evaluate(size => { document.documentElement.style.fontSize = size; }, oldFontSize);
  await page.waitForFunction(() => document.querySelector('#chapter-hover').hidden);
  await page.locator('.chapter-details > summary').click();
  await page.screenshot({ path: join(output, 'remaining-320.png') });
  await page.setViewportSize({ width: 800, height: 700 });
  await page.locator('#chapter-track').evaluate(el => {
    el.value = '2'; el.dispatchEvent(new Event('input', { bubbles: true }));
  });
  assert.match(await page.locator('#chapter-preview-position').textContent(), /^Seek to sentence 2\/\d+$/);
  assert.match(await page.locator('#chapter-position').textContent(), /^Sentence 1\//);
  assert.equal(await page.locator('#chapter-preview-state').textContent(), 'Queued, ASR Ready');
  assert.equal(await page.locator('#chapter-preview-state').evaluate(el => getComputedStyle(el, '::before').backgroundColor), 'rgb(83, 168, 134)');
  assert.match(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /Seek to sentence 2\/\d+ · Queued, ASR Ready/);
  assert.match(await page.locator('#chapter-preview-eta').textContent(), /^After seek · Book left ~/);
  assert.match(await page.locator('#chapter-eta').textContent(), /^Book left ~/);
  assert.equal(await page.locator('#chapter-queue').isVisible(), true);
  await page.locator('#chapter-track').evaluate(el => el.dispatchEvent(new Event('change', { bubbles: true })));
  await page.waitForFunction(() => document.querySelector('#sentence-1.selected') && window.contexts.length >= 3);
  assert.equal(await page.locator('#chapter-track').inputValue(), '2');
  assert.match(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /Sentence 2\//);
  assert.match(await page.locator('#chapter-eta').textContent(), /^Book left ~/);
  assert.equal(await page.locator('#chapter-queue').isVisible(), true);
  assert.equal(await page.locator('#chapter-preview-state').isHidden(), true);
  assert.equal(await page.evaluate(() => window.contexts[1].state), 'closed');
  await page.screenshot({ path: join(output, 'seek.png') });
  const track = page.locator('#chapter-track');
  await page.setViewportSize({ width: 320, height: 640 });
  await track.scrollIntoViewIfNeeded();
  const rect = await track.boundingBox();
  const total = Number(await track.getAttribute('max'));
  const target = Math.floor(total * 0.55);
  const committedValue = await track.inputValue();
  const committedMarker = await page.locator('#chapter-marker').boundingBox();
  const committedText = await page.locator('#chapter-position').textContent();
  const queueBeforeSeek = await page.locator('#chapter-queue').textContent();
  const sessionsBeforeSeek = await page.evaluate(() => window.contexts.length);
  await page.mouse.move(rect.x + rect.width * 0.1, rect.y + rect.height / 2);
  await page.mouse.down();
  await page.mouse.move(rect.x + rect.width * 0.55, rect.y + rect.height / 2);
  assert.match(await page.locator('#chapter-preview-position').textContent(), new RegExp(`Seek to sentence ${target + 1}/`));
  assert.equal(await track.inputValue(), committedValue, 'the range still exposes the committed value during a held seek');
  assert.deepEqual(await page.locator('#chapter-marker').boundingBox(), committedMarker);
  assert.equal(await page.locator('#chapter-position').textContent(), committedText);
  assert.equal(await page.locator('#chapter-queue').textContent(), queueBeforeSeek);
  assert.match(await page.locator('#chapter-preview-eta').textContent(), /^After seek · Book left ~/);
  assert.deepEqual(await track.boundingBox(), rect);
  assert.equal(await page.locator('#chapter-preview-state').isVisible(), true);
  assert.ok((await page.locator('#chapter-seek-marker').boundingBox()).x > committedMarker.x);
  await page.screenshot({ path: join(output, 'seek-preview.png') });
  await page.keyboard.press('Escape');
  await page.locator('#chapter-seek-preview').waitFor({ state: 'hidden' });
  assert.equal(await page.locator('#chapter-seek-marker').isHidden(), true);
  await page.mouse.up();
  assert.equal(await track.inputValue(), committedValue);
  assert.equal(await page.evaluate(() => window.contexts.length), sessionsBeforeSeek);

  await page.mouse.move(rect.x + rect.width * 0.55, rect.y + rect.height / 2);
  await page.mouse.down();
  await page.locator('#chapter-seek-preview').waitFor({ state: 'visible' });
  await page.locator('#show-search').evaluate(button => button.click());
  await page.locator('#chapter-seek-preview').waitFor({ state: 'hidden' });
  await page.mouse.up();
  assert.equal(await track.inputValue(), committedValue);
  assert.equal(await page.evaluate(() => window.contexts.length), sessionsBeforeSeek);
  await page.keyboard.press('Escape');
  await page.locator('#book-search').waitFor({ state: 'hidden' });

  await page.mouse.move(rect.x + rect.width * 0.1, rect.y + rect.height / 2);
  await page.mouse.down();
  await page.mouse.move(rect.x + rect.width * 0.55, rect.y + rect.height / 2);
  await page.mouse.up();
  await page.waitForFunction(index => document.querySelector(`#sentence-${index}.selected`), target);
  assert.equal(await track.inputValue(), String(target + 1));
  assert.equal(await page.locator('#chapter-seek-marker').isHidden(), true);
  const touch = await page.context().newCDPSession(page);
  const sendTouch = (type, fraction) => touch.send('Input.dispatchTouchEvent', {
    type, touchPoints: fraction == null ? [] : [{ x: rect.x + rect.width * fraction, y: rect.y + rect.height / 2 }],
  });
  try {
    await sendTouch('touchStart', 0.15);
    await sendTouch('touchMove', 0.85);
    await page.waitForFunction(index => document.querySelector('#chapter-preview-position').textContent.startsWith(`Seek to sentence ${index}/`),
      Math.floor(total * 0.85) + 1);
    assert.equal(await track.inputValue(), String(target + 1));
    await sendTouch('touchCancel');
    await page.locator('#chapter-seek-preview').waitFor({ state: 'hidden' });
    assert.equal(await track.inputValue(), String(target + 1));
  } finally {
    await touch.detach();
  }
  await page.setViewportSize({ width: 800, height: 700 });
  await track.focus();
  await page.keyboard.press('End');
  await page.waitForFunction(index => document.querySelector(`#sentence-${index}.selected`), total - 1);
  assert.equal(await track.inputValue(), String(total));
  await stopPlayback(page);
  const beforeKeyboard = await page.evaluate(() => window.contexts.length);
  await page.locator('#sentence-1').focus();
  await page.keyboard.press('Enter');
  await page.waitForFunction(count => window.contexts.length > count && document.querySelector('#sentence-1.selected'), beforeKeyboard);
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  const beforeClick = await page.evaluate(() => window.contexts.length);
  await page.locator('#sentence-2').click();
  await page.waitForFunction(count => window.contexts.length > count && document.querySelector('#sentence-2.selected'), beforeClick);
  assert.equal(await page.locator('#chapter-position').textContent(), 'Sentence 3/13 · 15%');
  assert.equal(await page.evaluate(index => window.contexts[index - 1].state, beforeClick), 'closed');
  const query = (await page.locator('#sentence-2').textContent()).trim().slice(0, 35);
  await page.locator('#show-search').click();
  assert.equal(await page.evaluate(() => document.activeElement.id), 'search');
  await page.locator('#search').fill('x');
  assert.equal(await page.locator('#search-status').textContent(), 'Type at least 2 characters.');
  await page.locator('#search').fill('thisisnotaphraseinthisbook');
  await page.waitForFunction(() => document.querySelector('#search-status').textContent === 'No matches found.');
  await page.locator('#search').fill(query);
  await page.waitForFunction(() => document.querySelector('#results button'));
  assert.match(await page.locator('#search-status').textContent(), /\d+ match(?:es)?/);
  assert.equal((await page.locator('#results button mark').first().textContent()).toLowerCase(), query.toLowerCase());
  assert.match(await page.locator('#results .search-result-location').first().textContent(), /Chapter \d+, Page \d+/);
  const beforeSearch = await page.evaluate(() => window.contexts.length);
  await page.locator('#results button').first().click();
  await page.waitForFunction(count => window.contexts.length > count, beforeSearch);
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  assert.equal(await page.locator('#search').inputValue(), '');
  assert.equal(await page.locator('#search-status').textContent(), '');
  assert.equal(await page.locator('#results button').count(), 0);
  assert.equal(await page.locator('#book-search').isHidden(), true);
  assert.equal(await page.evaluate(() => document.activeElement.id), 'content');
  const selected = Number((await page.locator('.sentence.selected').getAttribute('id')).slice('sentence-'.length));
  const forward = Math.min(selected + 4, total - 1);
  const beforeSkip = await page.evaluate(() => window.contexts.length);
  await page.evaluate(() => window.mediaActions.seekforward());
  await page.waitForFunction(({ count, index }) => window.contexts.length > count && document.querySelector(`#sentence-${index}.selected`), { count: beforeSkip, index: forward });
  assert.equal(await page.evaluate(index => window.contexts[index - 1].state, beforeSkip), 'closed');
  await stopPlayback(page);
  const beforeBack = await page.evaluate(() => window.contexts.length);
  await page.locator('#skip-back').click();
  await page.waitForFunction(({ count, index }) => window.contexts.length > count && document.querySelector(`#sentence-${index}.selected`), { count: beforeBack, index: Math.max(forward - 4, 0) });
  await page.locator('#chapter-track').focus();
  const beforeInput = await page.evaluate(() => window.contexts.length);
  await page.keyboard.press('ArrowRight');
  // Native range changes seek once; the global shortcut must not add a second skip.
  await page.waitForFunction(count => window.contexts.length > count, beforeInput);
  await page.waitForTimeout(50);
  assert.equal(await page.evaluate(() => window.contexts.length), beforeInput + 1);
  const beforeShortcut = await page.evaluate(() => window.contexts.length);
  await page.locator('#content').evaluate(el => { el.tabIndex = -1; el.focus(); });
  const beforeIndex = Number((await page.locator('.sentence.selected').getAttribute('id')).slice('sentence-'.length));
  await page.keyboard.press('ArrowRight');
  await page.waitForFunction(({ count, index }) => window.contexts.length > count && document.querySelector(`#sentence-${index}.selected`), { count: beforeShortcut, index: Math.min(beforeIndex + 4, total - 1) });
  await page.locator('#reader-options > summary').click();
  await page.locator('#volume').fill('35');
  assert.equal(await page.locator('#volume-value').textContent(), '35%');
  assert.equal(await page.evaluate(() => window.contexts.at(-1).gains[1].gain.value), 0.35);
  assert.equal(await page.evaluate(() => window.contexts.at(-1).gains[1].target === window.contexts.at(-1).gains[0]), true);
  await page.locator('#mute').click();
  assert.equal(await page.evaluate(() => window.contexts.at(-1).gains[1].gain.value), 0);
  assert.equal(await page.locator('#mute').textContent(), 'Unmute');
  await page.locator('#mute').click();
  assert.equal(await page.evaluate(() => window.contexts.at(-1).gains[1].gain.value), 0.35);
  assert.equal(await page.evaluate(() => window.contexts.at(-1).gains[0].gain.value), 1);
  await page.evaluate(() => {
    const setting = document.querySelector('#background-playback');
    setting.checked = false; setting.dispatchEvent(new Event('change', { bubbles: true }));
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  assert.equal(await page.evaluate(() => window.fakeMediaSession.metadata), null);
  assert.equal(await page.evaluate(() => window.mediaActions.play), null);
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: false, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
    document.querySelector('#play').click();
    document.querySelector('#play').click();
    Object.defineProperty(document, 'hidden', { value: false, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  assert.equal(await page.locator('#play').textContent(), 'Resume', 'manual playback changes cancel automatic resume');
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  await page.evaluate(() => {
    const setting = document.querySelector('#background-playback');
    setting.checked = true; setting.dispatchEvent(new Event('change', { bubbles: true }));
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: false, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.locator('#content').evaluate(el => el.focus());
  await page.keyboard.press('Space');
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  assert.equal(await page.evaluate(() => window.fakeMediaSession.playbackState), 'paused');
  await page.evaluate(() => window.mediaActions.play());
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  await page.evaluate(() => window.mediaActions.pause());
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  await page.keyboard.press('Space');
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  const contextsBeforeSpeed = await page.evaluate(() => window.contexts.length);
  await page.waitForFunction(() => window.contexts.at(-1).scheduled > 0);
  const sourcesBeforeSpeed = await page.evaluate(() => window.contexts.at(-1).scheduled);
  await page.keyboard.press(']');
  assert.equal(await page.locator('#playback-rate').textContent(), '1.25×');
  assert.equal(await page.evaluate(() => window.contexts.length), contextsBeforeSpeed);
  assert.ok(await page.evaluate(() => window.contexts.at(-1).scheduled) > sourcesBeforeSpeed);
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  await page.keyboard.press('[');
  assert.equal(await page.locator('#playback-rate').textContent(), '1×');
  assert.equal(await page.evaluate(() => window.contexts.length), contextsBeforeSpeed);
  await page.keyboard.press('Space');
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  await page.keyboard.press(']');
  assert.equal(await page.locator('#playback-rate').textContent(), '1.25×');
  assert.equal(await page.locator('#play').textContent(), 'Resume');
  assert.equal(await page.evaluate(() => window.contexts.length), contextsBeforeSpeed);
  await page.keyboard.press('[');
  await page.keyboard.press('Space');
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  await page.keyboard.press('M');
  assert.equal(await page.locator('#volume').inputValue(), '0');
  await page.keyboard.press('m');
  assert.equal(await page.locator('#volume').inputValue(), '35');
  await page.keyboard.press('T');
  assert.equal(await page.locator('#theme').inputValue(), 'sepia');
  await page.keyboard.press('t');
  await page.keyboard.press('t');
  assert.equal(await page.locator('#theme').inputValue(), 'dark');
  await page.locator('#show-search').click();
  await page.keyboard.type('mt');
  assert.equal(await page.locator('#search').inputValue(), 'mt');
  assert.equal(await page.locator('#volume').inputValue(), '35');
  assert.equal(await page.locator('#theme').inputValue(), 'dark');
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('#book-search').isHidden(), true);
  await page.locator('#content').evaluate(el => el.focus());
  const playingIndex = Number((await page.locator('.sentence.selected').getAttribute('id')).slice('sentence-'.length));
  const beforeStep = await page.evaluate(() => window.contexts.length);
  await page.keyboard.press('ArrowDown');
  await page.waitForFunction(({ count, index }) => window.contexts.length > count && document.querySelector(`#sentence-${index}.selected`), { count: beforeStep, index: playingIndex + 1 });
  await page.keyboard.press('Space');
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  const pausedContexts = await page.evaluate(() => window.contexts.length);
  await page.keyboard.press('ArrowUp');
  assert.equal(await page.locator('.sentence.selected').getAttribute('id'), `sentence-${playingIndex}`);
  assert.equal(await page.evaluate(() => window.contexts.length), pausedContexts);
  assert.equal(await page.locator('#play').textContent(), 'Play');
  await page.locator('#chapter').selectOption('1');
  await page.locator('#content').evaluate(el => el.focus());
  const stoppedContexts = await page.evaluate(() => window.contexts.length);
  await page.evaluate(() => window.mediaActions.previoustrack());
  assert.equal(await page.locator('#chapter').inputValue(), '0');
  assert.equal(await page.locator('#chapter-track').inputValue(), String(initialTotal));
  await page.evaluate(() => window.mediaActions.nexttrack());
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  assert.equal(await page.locator('#chapter-track').inputValue(), '1');
  assert.equal(await page.evaluate(() => window.contexts.length), stoppedContexts);
  await page.locator('#chapter').selectOption('0');
  await page.locator('#chapter-track').evaluate(el => {
    el.value = el.max; el.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await page.waitForFunction(count => window.contexts.length > count, stoppedContexts);
  await page.locator('#reader-options').evaluate(el => { el.open = true; });
  await page.locator('#sleep').selectOption('chapter');
  await page.locator('#reader-options').evaluate(el => { el.open = false; });
  await page.locator('#content').evaluate(el => el.focus());
  const timedContexts = await page.evaluate(() => window.contexts.length);
  await page.keyboard.press('ArrowDown');
  assert.equal(await page.locator('#chapter').inputValue(), '1');
  assert.equal(await page.locator('#sleep').inputValue(), 'off');
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.locator('#status').textContent(), 'Sleep timer finished.');
  assert.equal(await page.evaluate(() => window.contexts.length), timedContexts);
  await page.keyboard.press(']');
  assert.equal(await page.locator('#playback-rate').textContent(), '1.25×');
  await page.reload();
  assert.equal(await page.locator('#volume').inputValue(), '35');
  assert.equal(await page.locator('#playback-rate').textContent(), '1.25×');
  assert.equal(await page.locator('#background-playback').isChecked(), true);
  assert.equal(await page.locator('#word-mode').isChecked(), true);
  const restoredReaderSettings = page.locator('.transport > #reader-options > summary');
  await restoredReaderSettings.click();
  await page.locator('#mute').click();
  await page.addInitScript(() => {
    // The final test stalls cold synthesis at a chapter with no ready audio.
    const get = IDBObjectStore.prototype.get;
    IDBObjectStore.prototype.get = function (key) {
      if (this.name === 'prepared-speech') throw new DOMException('No disk audio for this fixture', 'NotReadableError');
      return get.call(this, key);
    };
  });
  await page.reload();
  assert.equal(await page.locator('#volume').inputValue(), '0');
  await restoredReaderSettings.click();
  await page.locator('#mute').click();
  assert.equal(await page.locator('#volume').inputValue(), '35');
  // The audio-wait case below deliberately stalls the raw audio stream.
  await page.locator('#word-mode').uncheck();
  await page.locator('#reader-options').evaluate(el => { el.open = false; });
  await page.locator('#chapter').selectOption({ index: await page.locator('#chapter option').count() - 1 });
  const previousContexts = await page.evaluate(() => window.contexts.length);
  await page.locator('#chapter-track').evaluate(el => {
    el.value = el.max; el.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await page.waitForFunction(count => window.contexts.length > count && window.contexts.at(-1).scheduled > 0, previousContexts);
  await page.evaluate(() => { window.contexts.at(-1).currentTime = 5; });
  await page.waitForFunction(() => document.querySelector('#status').textContent === 'Playback finished.');
  assert.match(await page.locator('#chapter-position').textContent(), / · 100%$/);
  assert.equal(await page.locator('#chapter-eta').textContent(), 'Book complete');
  assert.equal(await page.locator('#chapter-queue').textContent(), '0 ready');
  const completedTime = await page.locator('#chapter-time').textContent();
  assert.match(completedTime, /^Chapter time: ~(\d+:\d+) \/ ~\1$/);
  await choosePlaybackRate(page, 2);
  assert.equal(await page.locator('#chapter-time').textContent(), completedTime,
    'changing speed after completion preserves the recorded chapter clock');
  await page.waitForFunction(async () => {
    const { readBookEntry } = await import('/storage.js');
    const saved = await readBookEntry(new URLSearchParams(location.hash.slice(1)).get('book'));
    return saved?.finished && saved.completedChapterMs > 0;
  });
  await page.reload();
  await page.waitForFunction(() => document.querySelector('#chapter-eta').textContent === 'Book complete');
  await page.locator('.chapter-details').evaluate(el => { el.open = true; });
  await page.waitForFunction(() => document.querySelector('#chapter-time').textContent !== '');
  assert.equal(await page.locator('#chapter-time').textContent(), completedTime,
    'natural completion retains the recorded chapter clock after reload');
  await page.setViewportSize({ width: 320, height: 640 });
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await page.locator('#chapter').selectOption('0');
  await choosePlaybackRate(page, 1);
  await page.evaluate(() => { window.holdFirstSentence = true; window.releaseFirstSentence = null; });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.releaseFirstSentence && window.contexts.at(-1).scheduled > 0);
  const wait = page.locator('#playback-wait');
  await page.evaluate(() => { window.contexts.at(-1).currentTime = 1.3; });
  await page.waitForFunction(() => document.querySelector('#sentence-0.audio-active'));
  await page.waitForTimeout(300);
  assert.equal(await wait.textContent(), '', 'normal gap gets no wait notice');
  await page.evaluate(() => { window.contexts.at(-1).currentTime = 1.65; });
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === 'Waiting for audio');
  assert.equal(await wait.isVisible(), true);
  assert.match(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /Sentence 1\/13.*0 ready ahead.*Waiting for audio/);
  assert.match(await page.locator('#chapter-queue').textContent(), /12 to prepare/);
  const summary = await page.locator('.chapter-timeline-summary').boundingBox();
  const timeline = await page.locator('#chapter-timeline').boundingBox();
  assert.ok(summary && timeline && summary.y + summary.height <= timeline.y + timeline.height, JSON.stringify({summary, timeline}));
  assert.equal(await page.locator('#status').textContent(), '');
  assert.equal(await page.locator('#play').textContent(), 'Pause');
  await page.screenshot({ path: join(output, 'waiting-320.png') });
  await page.locator('#play').click();
  assert.equal(await wait.textContent(), '');
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === 'Waiting for audio');
  await page.evaluate(() => window.releaseFirstSentence());
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === '');
  assert.doesNotMatch(await page.locator('#chapter-track').getAttribute('aria-valuetext'), /Waiting for audio/);
  await stopPlayback(page);

  // Stall the next aligned sentence after the first word-marked buffer plays.
  await page.reload();
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  const sessionSettings = page.locator('.transport > #reader-options > summary');
  await sessionSettings.click();
  await page.locator('#word-mode').check();
  await sessionSettings.click();
  assert.equal(await track.inputValue(), '1');
  await page.evaluate(() => { window.holdSentenceText = document.querySelector('#sentence-1').textContent; });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.releaseHeldSentence && window.contexts.at(-1)?.scheduled === 1);
  await page.evaluate(() => {
    const outputClock = window.contexts.at(-1);
    outputClock.currentTime = outputClock.starts[0] + 0.001;
  });
  await page.waitForFunction(() => CSS.highlights.has('narrator-spoken-word'));
  const alignedTrackBeforeWait = await track.boundingBox();
  // Hold the next highlight poll while the separate wait notice updates.
  await page.evaluate(() => {
    const schedule = window.setTimeout;
    const pending = [];
    window.deferredHighlightTicks = pending;
    window.setTimeout = (callback, delay, ...args) => delay > 0 && delay <= 25
      ? schedule(() => pending.push(() => callback(...args)), delay)
      : schedule(callback, delay, ...args);
    window.releaseHighlightTicks = () => {
      window.setTimeout = schedule;
      for (const tick of pending) tick();
    };
  });
  await page.waitForFunction(() => window.deferredHighlightTicks.length > 0);
  await page.evaluate(() => {
    const outputClock = window.contexts.at(-1);
    outputClock.currentTime = outputClock.starts[0] + 1.6;
  });
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === 'Waiting for audio');
  await page.waitForFunction(() => document.querySelector('#chapter-track').value === '2');
  assert.equal(await page.evaluate(() => CSS.highlights.has('narrator-spoken-word')), false);
  await page.evaluate(() => window.releaseHighlightTicks());
  assert.match(await track.getAttribute('aria-valuetext'), /Sentence 2\/13 · 8%.*preparing 2.*TTS: 1\/13.*Waiting for audio/);
  assert.deepEqual(await track.boundingBox(), alignedTrackBeforeWait);
  assert.equal(await page.locator('#sentence-0.audio-active, #sentence-1.audio-active').count(), 0);
  await page.screenshot({ path: join(output, 'waiting-aligned-320.png') });
  await page.locator('#play').click();
  assert.equal(await track.inputValue(), '2');
  assert.equal(await wait.textContent(), '');
  assert.deepEqual(await track.boundingBox(), alignedTrackBeforeWait);
  await page.locator('#play').click();
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === 'Waiting for audio');
  assert.equal(await track.inputValue(), '2');
  assert.deepEqual(await track.boundingBox(), alignedTrackBeforeWait);
  await page.setViewportSize({ width: 640, height: 210 });
  const bounds = await page.evaluate(() => {
    const rect = selector => document.querySelector(selector).getBoundingClientRect().toJSON();
    return { header: rect('.reader-header'), notice: rect('#playback-wait'), queue: rect('#chapter-queue'),
      player: rect('#player-footer'), controls: rect('.transport') };
  });
  assert.ok(bounds.notice.top >= bounds.header.bottom && bounds.notice.right <= bounds.player.left &&
    bounds.notice.height > 0 && bounds.queue.bottom <= bounds.controls.top && bounds.controls.bottom <= 210,
    JSON.stringify(bounds));
  await page.screenshot({ path: join(output, 'waiting-aligned-640.png') });
  const chapterDetailsToggle = page.locator('.chapter-details > summary');
  await chapterDetailsToggle.click();
  const stats = await page.locator('#chapter-details-body').boundingBox();
  assert.ok(stats && stats.y >= bounds.notice.bottom && stats.y + stats.height <= 210, JSON.stringify(stats));
  await chapterDetailsToggle.click();
  await track.evaluate(slider => {
    slider.value = '10';
    slider.dispatchEvent(new Event('input', { bubbles: true }));
  });
  const pendingSeek = await page.locator('#chapter-seek-preview').boundingBox();
  assert.ok(pendingSeek && pendingSeek.y >= bounds.notice.bottom, JSON.stringify(pendingSeek));
  await page.keyboard.press('Escape');
  assert.equal(await track.inputValue(), '2');
  assert.equal(await wait.textContent(), 'Waiting for audio');
  await page.evaluate(() => window.releaseHeldSentence());
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent === '' && window.contexts.at(-1).scheduled >= 2);
  await page.evaluate(() => {
    const outputClock = window.contexts.at(-1);
    outputClock.currentTime = outputClock.starts[1] + 0.001;
  });
  await page.waitForFunction(() => {
    const range = [...(CSS.highlights.get('narrator-spoken-word') ?? [])][0];
    return range?.startContainer.parentElement.closest('.sentence')?.id === 'sentence-1';
  });
  assert.equal(await track.inputValue(), '2');
  await stopPlayback(page);
  console.log('Web timeline, mixed-speed clock, navigation, preparation waits and word marks across a drain: passed');

  await page.evaluate(async () => {
    const { listBooks, removeBook } = await import('/storage.js');
    for (const book of await listBooks()) await removeBook(book.id);
    localStorage.setItem('narrator-web-word-highlights', 'off');
    localStorage.setItem('narrator-web-playback-rate', '1');
  });
  await page.goto('https://reader.example/');
  await page.setViewportSize({ width: 320, height: 640 });
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  await page.evaluate(() => {
    window.longSentenceText = document.querySelector('#sentence-0').textContent;
    window.holdSentenceText = document.querySelector('#sentence-1').textContent;
  });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.releaseLongSentence && window.contexts.at(-1).scheduled === 1);
  assert.equal(await page.locator('#chapter-remaining').textContent(), 'Chapter left: at least 1m 28s');
  await page.locator('#play').click();
  const longTrackBounds = await track.boundingBox();
  await page.mouse.move(longTrackBounds.x + longTrackBounds.width * 0.5 / 13, longTrackBounds.y + longTrackBounds.height / 2);
  await page.mouse.down();
  assert.equal(await page.locator('#chapter-preview-eta').textContent(), 'After seek · Book left at least 1m 28s');
  assert.match(await track.getAttribute('aria-valuetext'), /Sentence 1\/13 · 0%.*12 to prepare/);
  assert.deepEqual(await track.boundingBox(), longTrackBounds);
  await page.screenshot({ path: join(output, 'live-long-sentence-held-320.png') });
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await page.locator('#play').click();
  await page.evaluate(() => {
    window.contexts.at(-1).currentTime = 84.05;
    window.releaseLongSentence();
  });
  await page.waitForFunction(() => window.releaseHeldSentence && document.querySelector('#sentence-0.audio-active'));
  assert.equal(await page.locator('#chapter-remaining').textContent(), 'Chapter left: ~1m 30s (rough)');
  assert.equal(await page.locator('#chapter-time').textContent(), 'Chapter time: ~1:24 / ~2:53');
  assert.equal(await page.locator('#chapter-retained').textContent(), 'Retained audio: 0/13');
  await stopPlayback(page);
  assert.equal(await page.locator('#chapter-remaining').textContent(), 'Chapter left: ~46s (rough)');
  console.log('Long live sentence: verified partial time bound, held seek, fully queued duration without cache, and Stop reset');

  await page.evaluate(() => {
    window.releaseLongSentence = null;
    window.longSentenceText = document.querySelector('#sentence-0').textContent;
  });
  await page.locator('#play').click();
  await page.waitForFunction(() => window.releaseLongSentence && window.contexts.at(-1).scheduled === 1);
  await page.evaluate(() => { window.contexts.at(-1).currentTime = 20.05; });
  await page.waitForFunction(() => document.querySelector('#chapter-time').textContent.startsWith('Chapter time: ~0:20 / at least '));
  await page.locator('#play').click();
  const pausedLongTrack = await track.inputValue();
  await choosePlaybackRate(page, 2);
  const changedClock = await page.locator('#chapter-time').textContent();
  assert.match(changedClock, /^Chapter time: ~0:20 \/ at least 0:5[34]$/);
  assert.match(await page.locator('#chapter-remaining').textContent(), /^Chapter left: at least 3[34]s$/);
  assert.equal(await track.inputValue(), pausedLongTrack);
  console.log(`Paused partial chapter after 1× to 2×: ${changedClock}`);
  await stopPlayback(page);
  await choosePlaybackRate(page, 1);

  await page.locator('#chapter').selectOption('1');
  const nextChapterStart = await page.locator('.sentence.selected').textContent();
  await page.locator('#chapter').selectOption('0');
  await page.evaluate(text => {
    window.releaseHeldSentence = null;
    window.holdSentenceText = text;
  }, nextChapterStart);
  const chapterTrackBounds = await track.boundingBox();
  await track.evaluate(el => {
    el.value = el.max;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await page.waitForFunction(() => window.releaseHeldSentence && window.contexts.at(-1).scheduled === 1);
  await page.evaluate(() => {
    const clock = window.contexts.at(-1);
    clock.currentTime = clock.starts[0] + 0.05;
  });
  await page.waitForFunction(() => document.querySelector('.sentence.selected.audio-active'));
  assert.match(await page.locator('#chapter-position').textContent(), /Sentence 13\/13 · 92%/);
  await page.evaluate(() => {
    const clock = window.contexts.at(-1);
    clock.currentTime = clock.starts[0] + 1.6;
  });
  await page.waitForFunction(() => document.querySelector('#playback-wait').textContent !== '');
  assert.equal(await page.locator('#chapter').inputValue(), '0');
  assert.match(await track.getAttribute('aria-valuetext'), /Sentence 13\/13 · 100%.*Chapter complete.*Preparing chapter 2/);
  assert.match(await page.locator('#chapter-eta').textContent(), /Book left/);
  assert.deepEqual(await track.boundingBox(), chapterTrackBounds);
  await page.screenshot({ path: join(output, 'chapter-end-wait-320.png') });
  await page.locator('#play').click();
  assert.match(await track.getAttribute('aria-valuetext'), /Sentence 13\/13 · 100%.*Chapter complete/);
  assert.equal(await wait.textContent(), '');
  assert.deepEqual(await track.boundingBox(), chapterTrackBounds);
  await page.waitForFunction(async () => {
    const { readBookEntry } = await import('/storage.js');
    const saved = await readBookEntry(new URLSearchParams(location.hash.slice(1)).get('book'));
    return saved?.chapter === 0 && saved.sentence === 12 && saved.finished && saved.completedChapterMs > 0;
  });
  await page.locator('#play').click();
  await page.evaluate(() => window.releaseHeldSentence());
  await page.waitForFunction(() => window.contexts.at(-1).scheduled >= 2);
  assert.equal(await page.locator('#chapter').inputValue(), '0');
  await page.evaluate(() => {
    const clock = window.contexts.at(-1);
    clock.currentTime = clock.starts[1] + 0.01;
  });
  await page.waitForFunction(() => document.querySelector('#chapter').value === '1');
  assert.match(await page.locator('#chapter-position').textContent(), /Sentence 1\/\d+ · 0%/);
  await stopPlayback(page);
  console.log('Chapter-end wait: verified completed position, next preparation, pause, saved clock, and audio-led handoff');
} finally { await browser.close(); }
