#!/usr/bin/env node
// Measures the real app and real TTS worker. No mocked audio or inference.
import { chromium } from '@playwright/test';
import { readFile, stat } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { performance } from 'node:perf_hooks';
import { basename, resolve } from 'node:path';
import os from 'node:os';

const url = process.env.BENCH_URL || 'http://127.0.0.1:3000';
const fixture = resolve(process.argv[2] || 'e2e/fixtures/sample.epub');
const iterations = Number(process.argv[3] || 3);
if (!Number.isSafeInteger(iterations) || iterations < 1 || iterations > 100) {
  throw new Error('iterations must be an integer between 1 and 100');
}
const bytes = await readFile(fixture);
const executablePath = process.env.BENCH_CHROMIUM_PATH || undefined;
// An explicitly forwarded CDP endpoint lets the same harness measure Chrome
// on a connected Android device. A fresh incognito context remains mandatory.
const cdp = process.env.BENCH_CDP_URL;
const browser = cdp ? await chromium.connectOverCDP(cdp) : await chromium.launch({
  executablePath,
  headless: true,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--autoplay-policy=no-user-gesture-required'],
});

const trials = [];
try {
  for (let i = 0; i < iterations; i++) {
    // New context gives each trial an empty IndexedDB, service-worker and cache
    // storage. OS page cache, server caches and browser processes remain warm.
    const context = await browser.newContext();
    await context.addInitScript(() => {
      const OriginalWorker = window.Worker;
      const events = [];
      window.__benchTtsEvents = events;
      window.__benchWorkers = [];
      let workerId = 0;
      window.Worker = class extends OriginalWorker {
        constructor(...args) {
          super(...args);
          window.__benchWorkers.push(this);
          window.__benchMakeWorker = () => new OriginalWorker(...args);
          const id = workerId++;
          this.addEventListener('message', ({ data }) => {
            if (!data || !['ready', 'chunk', 'complete', 'error'].includes(data.type)) return;
            events.push({ direction: 'in', worker: id, type: data.type,
              id: data.id ?? null, at: performance.now(), backend: data.backend ?? null,
              isLast: data.isLast ?? null, samples: data.audio?.length ?? data.wav?.length ?? null,
              sampleRate: data.sampleRate ?? null, duration: data.duration ?? null,
              error: data.message ?? null });
          });
          const originalPost = this.postMessage.bind(this);
          this.postMessage = (message, ...rest) => {
            if (['init', 'synthesize', 'synthesizeStreaming'].includes(message?.type)) {
              if (message.type === 'init') window.__benchWorkerInit = structuredClone(message);
              events.push({ direction: 'out', worker: id, type: message.type,
                id: message.id ?? null, at: performance.now(), text: message.text ?? null,
                speed: message.speed ?? null });
            }
            return originalPost(message, ...rest);
          };
        }
      };
    });
    const page = await context.newPage();
    try {
      const navigationStart = performance.now();
      await page.goto(url, { waitUntil: 'networkidle', timeout: 60_000 });
      await page.locator('input[type=file]').waitFor({ state: 'attached' });
      const navigationToFileInputReadyMs = performance.now() - navigationStart;
      const start = performance.now();
      // A controller filesystem path is not visible to Android Chrome over
      // CDP. A file payload is transferred to the browser instead. Local
      // runs keep the original path-based workflow for historical comparison.
      await page.locator('input[type=file]').setInputFiles(cdp ? {
        name: basename(fixture), mimeType: 'application/epub+zip', buffer: bytes,
      } : fixture);
      await page.waitForURL(/\/reader\//, { timeout: 90_000 });
      await page.locator('.sentence').first().waitFor({ state: 'visible', timeout: 90_000 });
      await page.waitForFunction(() => [...document.querySelectorAll('.sentence')]
        .some(element => element.getBoundingClientRect().height > 0 && element.textContent?.trim()),
        null, { timeout: 90_000 });
      const importToVisibleMs = performance.now() - start;
      const firstSentence = await page.evaluate(() => [...document.querySelectorAll('.sentence')]
        .find(element => element.getBoundingClientRect().height > 0 && element.textContent?.trim())?.textContent?.trim());
      if (process.env.BENCH_IMPORT_ONLY === '1') {
        trials.push({ navigationToFileInputReadyMs, importToFirstSentenceVisibleMs: importToVisibleMs, firstSentence });
        continue;
      }
      const play = page.locator('button.playback-btn.primary').first();
      await play.waitFor({ state: 'visible', timeout: 90_000 });
      await page.waitForFunction(() => window.__benchTtsEvents.some(e => e.type === 'ready'),
        null, { timeout: 180_000 });
      // The button is enabled during loading, so also wait until the spinner is
      // gone; a click during initialization does not necessarily start speech.
      await page.waitForFunction(() => {
        const button = document.querySelector('button.playback-btn.primary');
        return button && !button.disabled && !button.querySelector('.animate-spin');
      }, null, { timeout: 180_000 });
      await play.click();
      // Capture actual worker output. 'chunk' means generated PCM delivered to
      // the UI, not audible speaker output; no latency/quality claims follow.
      await page.waitForFunction(() => window.__benchTtsEvents.some(e =>
        e.direction === 'in' && (e.type === 'complete' || e.type === 'chunk')),
        null, { timeout: 180_000 });
      const events = await page.evaluate(() => window.__benchTtsEvents);
      const ready = events.find(e => e.type === 'ready');
      const init = events.find(e => e.type === 'init' && e.worker === ready?.worker);
      const output = events.find(e => e.direction === 'in' && (e.type === 'complete' || e.type === 'chunk'));
      const request = events.find(e => e.direction === 'out' && e.id === output?.id && e.worker === output.worker);
      if (!ready || !init || !output || !request) throw new Error('Worker events missing; unable to report TTS timing');
      // Stop app workers to avoid competing prefetch. Exercise the actual same
      // worker implementation in a fresh worker, then repeat identical requests
      // within that loaded worker to obtain separate initialization/warm data.
      const isolatedText = process.env.BENCH_TTS_TEXT ?? request.text;
      const isolated = await page.evaluate(async (text) => {
        window.__benchWorkers.forEach(worker => worker.terminate());
        const worker = window.__benchMakeWorker();
        try {
          const exchange = (message, terminal) => new Promise((resolve, reject) => {
            const timeout = setTimeout(() => { cleanup(); reject(new Error('Worker benchmark timed out')); }, 180_000);
            const start = performance.now();
            const onMessage = ({ data }) => {
              if (data?.type === 'error') { cleanup(); reject(new Error(data.message)); }
              else if (terminal(data)) { cleanup(); resolve({ ms: performance.now() - start,
                ...(message.type === 'synthesize' ? { inputText: message.text } : {}),
                samples: data.wav?.length ?? null, sampleRate: data.sampleRate ?? null,
                audioSeconds: data.duration ?? null, backend: data.backend ?? null }); }
            };
            const onError = error => { cleanup(); reject(new Error(error.message)); };
            function cleanup() { clearTimeout(timeout); worker.removeEventListener('message', onMessage); worker.removeEventListener('error', onError); }
            worker.addEventListener('message', onMessage); worker.addEventListener('error', onError);
            worker.postMessage(message);
          });
          const load = await exchange(window.__benchWorkerInit, data => data?.type === 'ready');
          const synthesis = [];
          for (let index = 0; index < 3; index++) {
            const id = `bench-${index}`;
            synthesis.push(await exchange({ type: 'synthesize', id, text, speed: 1, totalSteps: 2 },
              data => data?.type === 'complete' && data.id === id));
          }
          return { load, synthesis };
        } finally { worker.terminate(); }
      }, isolatedText);
      trials.push({ navigationToFileInputReadyMs, importToFirstSentenceVisibleMs: importToVisibleMs, firstSentence,
        workerModelInitMs: ready.at - init.at, backend: ready.backend,
        firstPcmDeliveryMs: output.at - request.at, requestType: request.type,
        inputText: request.text, outputType: output.type, firstChunkSamples: output.samples,
        sampleRate: output.sampleRate, wholeAudioDurationSeconds: output.duration,
        isolatedSameTextWorker: { ...isolated, inputText: isolated.synthesis[0]?.inputText } });
    } finally { await context.close(); }
  }
  const metadata = await stat(fixture);
  console.log(JSON.stringify({ schema: 1, kind: 'current-web-app', timestamp: new Date().toISOString(),
    environment: { platform: os.platform(), release: os.release(), arch: os.arch(), cpus: os.cpus().length,
      cpu: os.cpus()[0]?.model, browser: browser.version(), url, headless: !cdp,
      browserLocation: cdp ? 'remote-cdp' : 'local', hostMetadataDescribes: cdp ? 'controller-not-device' : 'browser-host' },
    fixture: { path: fixture, bytes: metadata.size, sha256: createHash('sha256').update(bytes).digest('hex') },
    notes: ['Fresh browser context per trial; OS and browser process caches may be warm.',
      'Import timing includes file transfer, parsing, storage, navigation and first visible sentence.',
      'TTS timing ends at worker PCM delivery, not audible playback.',
      ...(process.env.BENCH_IMPORT_ONLY === '1' ? ['Import-only: TTS is not measured; normal app initialization may still run.'] : []),
      'Headless desktop results do not establish Android performance.'], trials }, null, 2));
} finally { await browser.close(); }
