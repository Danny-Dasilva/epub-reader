// Read the mixed output during a live rate change and a queued sentence join.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const rapid = process.argv.includes('--rapid');
const browser = await chromium.launch({ headless: true, args: ['--autoplay-policy=no-user-gesture-required'],
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage();
  await page.route('https://reader.example/**', async route => {
    const path = new URL(route.request().url()).pathname.slice(1);
    if (!path) return route.fulfill({ contentType: 'text/html', body: '<!doctype html>' });
    if (path.includes('..')) return route.abort();
    try { return route.fulfill({ contentType: 'text/javascript', body: await readFile(join(root, path)) }); }
    catch { return route.fulfill({ status: 404 }); }
  });
  await page.goto('https://reader.example/');
  const result = await page.evaluate(async rapid => {
    const { SpeechPlayer } = await import('/speech.js');
    const original = AudioContext.prototype.createGain;
    const startSource = AudioBufferSourceNode.prototype.start;
    const context = new AudioContext({ sampleRate: 24000 });
    const worklet = URL.createObjectURL(new Blob([`
      class OutputCapture extends AudioWorkletProcessor {
        process(inputs) {
          const samples = inputs[0]?.[0];
          if (samples) this.port.postMessage({ frame: currentFrame, samples });
          return true;
        }
      }
      registerProcessor('capture-output', OutputCapture);
    `], { type: 'text/javascript' }));
    try { await context.audioWorklet.addModule(worklet); }
    finally { URL.revokeObjectURL(worklet); }
    const recorded = [];
    let tap, player, count = 0, ready;
    let stallActiveStart = false, stalled = false;
    const prepared = new Promise(resolve => { ready = resolve; });
    AudioBufferSourceNode.prototype.start = function (when, offset, ...args) {
      const result = startSource.apply(this, arguments);
      if (stallActiveStart && offset > 0 && !stalled) {
        stalled = true;
        // Let the audio thread render while the main thread is occupied just
        // after the active sentence's replacement has been submitted.
        const deadline = performance.now() + 40;
        while (performance.now() < deadline) { /* intentional stall */ }
      }
      return result;
    };
    AudioContext.prototype.createGain = function () {
      const node = original.call(this);
      const audioContext = this;
      const connect = node.connect.bind(node);
      node.connect = (destination, ...args) => {
        if (!tap && destination === audioContext.destination) {
          tap = new AudioWorkletNode(context, 'capture-output');
          tap.port.onmessage = ({data: { frame, samples }}) => {
            for (let i = 0; i < samples.length; i++) recorded[frame + i] = samples[i];
          };
          tap.connect(context.destination);
          connect(tap);
        }
        return connect(destination, ...args);
      };
      return node;
    };
    const words = [], segments = [], status = [];
    try {
      player = new SpeechPlayer(message => status.push(message));
      player.modelPromise = Promise.resolve({ sampleRate: 24000, stream() {
        return { cancel() {}, async *[Symbol.asyncIterator]() {
          // The positive offset distinguishes a silent gap from zero crossings.
          yield Float32Array.from({ length: 24000 }, (_, i) => 0.11 + 0.09 * Math.sin(i * 440 * Math.PI / 12000));
        } };
      } });
      const alignment = { createAligner: async () => ({ close() {}, async prepare() {}, async align() {
        return [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 12000 },
          { sourceStart: 2, sourceEnd: 3, startFrame: 12000, endFrame: 24000 }];
      } }), onWarning() {}, onWarningClear() {}, onWord(segment, word) {
        if (word) words.push({ segment: segment.text, word: word.sourceStart, at: context.currentTime });
      } };
      const playback = player.play([{ chapter: 0, start: 0, text: 'a b' }, { chapter: 0, start: 1, text: 'c d' }],
        (_index, segment) => segments.push(segment.text), alignment, 'phonon', { onPrepared() { if (++count === 2) ready(); } }, { context });
      await prepared;
      const originalContext = player.context;
      const switchAt = context.currentTime + 0.25;
      while (context.currentTime < switchAt) await new Promise(resolve => setTimeout(resolve, 10));
      const changedAt = context.currentTime;
      const precedingRatesAccepted = !rapid || (player.setRate(1.5) && player.setRate(0.75));
      stallActiveStart = true;
      const accepted = player.setRate(2);
      stallActiveStart = false;
      const sameContext = originalContext === player.context;
      await playback;
      await new Promise(resolve => setTimeout(resolve, 80));
      const first = recorded.findIndex(x => Math.abs(x) > 0.05);
      const last = recorded.findLastIndex(x => Math.abs(x) > 0.05);
      let longestZero = 0, run = 0, peak = 0, peakFrame = 0, aboveTarget = 0;
      let firstAboveTarget = null, lastAboveTarget = null;
      for (let i = first; i <= last; i++) {
        const amplitude = Math.abs(recorded[i] ?? 0);
        if (amplitude > peak) { peak = amplitude; peakFrame = i; }
        if (amplitude > 0.205) {
          aboveTarget++;
          firstAboveTarget ??= i;
          lastAboveTarget = i;
        }
        if (Math.abs(recorded[i] ?? 0) < 0.005) { run++; longestZero = Math.max(longestZero, run); } else run = 0;
      }
      const begin = first + Math.round(0.5 * context.sampleRate);
      const end = first + Math.round(0.95 * context.sampleRate);
      let crossings = 0;
      for (let i = begin + 1; i < end; i++) if (recorded[i - 1] <= 0.11 && recorded[i] > 0.11) crossings++;
      return { rapid, precedingRatesAccepted, accepted, stalled, sameContext, sampleRate: context.sampleRate, first, last,
        longestZero, peak, peakFrame, aboveTarget, firstAboveTarget, lastAboveTarget,
        pitch: crossings * context.sampleRate / (end - begin), words, segments, status, changedAt };
    } finally {
      player?.stop();
      AudioContext.prototype.createGain = original;
      AudioBufferSourceNode.prototype.start = startSource;
      if (tap) { tap.port.close(); tap.disconnect(); }
    }
  }, rapid);
  assert.equal(result.precedingRatesAccepted, true);
  assert.equal(result.accepted, true);
  assert.equal(result.stalled, true);
  assert.equal(result.sameContext, true);
  assert.ok(result.first >= 0 && result.last > result.first, JSON.stringify(result));
  assert.ok(result.longestZero / result.sampleRate < 0.025, JSON.stringify(result));
  assert.equal(result.aboveTarget, 0, JSON.stringify(result));
  assert.ok(result.pitch > 420 && result.pitch < 460, JSON.stringify(result));
  assert.deepEqual(result.segments, ['a b', 'c d']);
  assert.deepEqual(result.words.map(word => [word.segment, word.word]), [['a b', 0], ['a b', 2], ['c d', 0], ['c d', 2]]);
  assert.ok(result.words.some(word => word.segment === 'a b' && word.word === 2 && word.at >= result.changedAt), JSON.stringify(result));
  assert.equal(result.status.at(-1), 'Playback finished.');
  console.log('Real Web Audio live rate smoke:', JSON.stringify(result));
} finally { await browser.close(); }
