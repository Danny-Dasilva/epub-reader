// Full reader integration with a deterministic Web Audio clock and model.
// The separate offline-render test validates actual sample-level gain behavior.
import { stopPlayback, usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  for (const aligned of [false, true]) {
    for (const armAfterQueue of [false, true]) {
      const context = await browser.newContext({ viewport: { width: 320, height: 640 } });
      await usePhonon(context);
      const page = await context.newPage();
      await page.addInitScript(() => {
        window.speechInputs = [];
        window.fakeContexts = [];
        window.AudioContext = class {
          constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.gainEvents = []; this.scheduled = 0; window.fakeContexts.push(this); }
          async resume() { this.state = 'running'; }
          async suspend() { this.state = 'suspended'; }
          async close() { this.state = 'closed'; }
          createGain() {
            const owner = this;
            return { connect() {}, disconnect() {}, gain: {
              setValueAtTime(value, at) { owner.gainEvents.push({ value, at }); },
              cancelScheduledValues(at) { owner.gainEvents = owner.gainEvents.filter(event => event.at < at); },
            } };
          }
          createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
          createBufferSource() { const owner = this; return { connect() {}, stop() {}, start() { owner.scheduled++; } }; }
        };
      });
      await page.route('https://reader.example/vendor/phonon-tts/index.js', route => route.fulfill({
        status: 200, contentType: 'text/javascript', body: `export class PhononTTS {
          static async load() { return { sampleRate: 24000, stream(text) {
            window.speechInputs.push(text); return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(2400); } };
          } }; }
        }`,
      }));
      await page.route('https://reader.example/alignment-service.js', route => route.fulfill({
        status: 200, contentType: 'text/javascript', body: `export class WordAlignmentClient {
          async prepare() {} async align() { return []; } close() {}
        }`,
      }));
      await page.route('https://reader.example/**', async route => {
        const path = new URL(route.request().url()).pathname;
        if (path === '/vendor/phonon-tts/index.js' || path === '/alignment-service.js') return route.fallback();
        const file = path === '/' ? 'index.html' : path.slice(1);
        if (file.includes('..')) return route.abort();
        try {
          const contentType = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
          return route.fulfill({ status: 200, contentType, body: await readFile(join(root, file)) });
        } catch { return route.fulfill({ status: 404 }); }
      });
      await page.goto('https://reader.example/');
      const setSleep = async value => {
        await page.locator('#reader-options > summary').click();
        await page.locator('#sleep').selectOption(value);
        await page.locator('#reader-options > summary').click();
      };
      await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
      await page.waitForFunction(() => !document.querySelector('#play').disabled);
      assert.equal(await page.locator('#chapter').inputValue(), '0');
      if (aligned) {
        assert.equal(await page.locator('#word-mode').isDisabled(), false, 'Chromium must support CSS highlights');
        await page.locator('#reader-options > summary').click(); await page.locator('#word-mode').check(); await page.locator('#reader-options > summary').click();
      }
      if (!armAfterQueue) await setSleep('chapter');
      await page.locator('#play').click();
      if (armAfterQueue) {
        await page.waitForFunction(() => window.speechInputs.some(text => text.includes('Welcome to chapter two')), null, { timeout: 10_000 });
        await setSleep('chapter');
      }
      await page.waitForFunction(() => window.fakeContexts[0]?.gainEvents.some(event => event.value === 0), null, { timeout: 10_000 });
      let boundary = await page.evaluate(() => window.fakeContexts[0].gainEvents.find(event => event.value === 0).at);
      // A pause must not advance the audio-clock deadline or cancel it.
      await page.locator('#play').click();
      assert.equal(await page.locator('#play').textContent(), 'Resume');
      await page.waitForFunction(() => window.fakeContexts[0].state === 'suspended');
      await page.waitForTimeout(60);
      assert.equal(await page.locator('#sleep').inputValue(), 'chapter');
      await page.locator('#play').click();
      await page.waitForFunction(() => window.fakeContexts[0].state === 'running');
      assert.ok(await page.evaluate(value => window.fakeContexts[0].gainEvents.some(event => event.value === 0 && event.at === value), boundary));
      if (armAfterQueue) {
        // Disarming before the boundary removes the scheduled mute; rearming
        // against the same queued audio restores the same cutoff.
        await page.locator('#reader-options > summary').click();
        assert.equal(await page.getByRole('timer', { name: 'Sleep timer remaining' }).textContent(), 'End of chapter');
        await page.getByRole('button', { name: 'Cancel sleep timer' }).click();
        await page.locator('#reader-options > summary').click();
        assert.equal(await page.evaluate(() => window.fakeContexts[0].gainEvents.some(event => event.value === 0)), false);
        await setSleep('chapter');
        boundary = await page.evaluate(() => window.fakeContexts[0].gainEvents.find(event => event.value === 0).at);
        assert.ok(Number.isFinite(boundary));
      }
      await page.evaluate(value => { window.fakeContexts[0].currentTime = value - 0.001; }, boundary);
      await page.waitForFunction(() => {
        const track = document.querySelector('#chapter-track');
        return track.value === track.max;
      });
      assert.equal(await page.locator('#sleep').inputValue(), 'chapter');
      assert.doesNotMatch(await page.locator('#chapter-position').textContent(), / · 100%$/);
      await page.evaluate(value => { window.fakeContexts[0].currentTime = value; }, boundary);
      await page.waitForFunction(() => document.querySelector('#status').textContent === 'Sleep timer finished.');
      assert.equal(await page.locator('#chapter').inputValue(), '0', 'sleep keeps the completed chapter visible');
      assert.match(await page.locator('#chapter-position').textContent(), / · 100%$/);
      assert.match(await page.locator('#chapter-eta').textContent(), /^Book left ~[1-9]/);
      assert.equal(await page.locator('#sleep').inputValue(), 'off');
      assert.equal(await page.locator('#sleep-indicator').textContent(), '');
      assert.equal(await page.locator('#reader-options > summary').getAttribute('aria-label'), 'Settings');
      assert.equal(await page.locator('#play').textContent(), 'Play');
      await page.locator('.chapter-details > summary').click();
      await page.waitForFunction(() => document.querySelector('#chapter-tts').textContent !== '');
      assert.match(await page.locator('#chapter-remaining').textContent(), /~0s/);
      assert.match(await page.locator('#chapter-time').textContent(), /~(\d+:\d+) \/ ~\1$/);
      assert.match(await page.locator('#chapter-tts').textContent(), /^TTS: 13\/13 \(100%\)$/);
      if (!aligned && !armAfterQueue) {
        const completedTime = await page.locator('#chapter-time').textContent();
        if (process.env.NARRATOR_RUN_OUT) {
          await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'chapter-sleep-completed-320.png') });
        }
        await page.waitForFunction(async () => {
          const { readBookEntry } = await import('/storage.js');
          const saved = await readBookEntry(new URLSearchParams(location.hash.slice(1)).get('book'));
          return saved?.chapter === 0 && saved.sentence === 12 && saved.finished && saved.completedChapterMs > 0;
        });
        await page.reload();
        await page.waitForFunction(() => !document.querySelector('#play').disabled);
        assert.equal(await page.locator('#chapter').inputValue(), '0');
        assert.match(await page.locator('#chapter-position').textContent(), / · 100%$/);
        assert.equal(await page.locator('#chapter-queue').textContent(), '0 ready');
        await page.locator('.chapter-details > summary').click();
        await page.waitForFunction(() => document.querySelector('#chapter-time').textContent !== '');
        assert.equal(await page.locator('#chapter-time').textContent(), completedTime,
          'the finished chapter retains its observed clock after reload');
        assert.deepEqual(await page.evaluate(() => window.speechInputs), []);
      }
      const resumeContext = await page.evaluate(() => window.fakeContexts.length);
      await page.locator('#play').click();
      await page.waitForFunction(index => window.fakeContexts[index]?.state === 'running' && window.fakeContexts[index]?.scheduled > 0, resumeContext);
      assert.equal(await page.locator('#chapter').inputValue(), '0', 'the completed chapter stays visible until the next one starts');
      assert.match(await page.locator('#chapter-position').textContent(), / · 100%$/);
      await page.evaluate(index => { window.fakeContexts[index].currentTime = .051; }, resumeContext);
      await page.waitForFunction(() => document.querySelector('#chapter').value === '1');
      assert.equal(await page.locator('#chapter').inputValue(), '1');
      assert.match(await page.locator('#chapter-position').textContent(), /^Sentence 1\/\d+ · 0%$/);
      assert.equal(await page.locator('#play').textContent(), 'Pause');
      if (!aligned && armAfterQueue) {
        await setSleep('chapter');
        await page.selectOption('#chapter', '2');
        assert.equal(await page.locator('#play').textContent(), 'Play', 'choosing a chapter stops playback');
        assert.equal(await page.locator('#sleep').inputValue(), 'chapter', 'chapter sleep follows the selection');
        assert.equal(await page.locator('#sleep-indicator').textContent(), '· Sleep');
        const finalContext = await page.evaluate(() => window.fakeContexts.length);
        const total = Number(await page.locator('#chapter-track').getAttribute('max'));
        await page.locator('#play').click();
        await page.waitForFunction(({ index, total }) => window.fakeContexts[index]?.scheduled === total, { index: finalContext, total });
        await page.evaluate(index => { window.fakeContexts[index].currentTime = 30; }, finalContext);
        await page.waitForFunction(() => document.querySelector('#status').textContent === 'Sleep timer finished.');
        assert.equal(await page.locator('#chapter').inputValue(), '2');
        assert.match(await page.locator('#chapter-position').textContent(), / · 100%$/);
        assert.equal(await page.locator('#chapter-eta').textContent(), 'Book complete');
        assert.equal(await page.locator('#chapter-eta').isVisible(), true);
        assert.equal(await page.locator('#chapter-queue').textContent(), '0 ready');
        assert.equal(await page.locator('#chapter-track').getAttribute('aria-describedby'), 'chapter-eta');
        assert.equal(await page.locator('#play').textContent(), 'Play');
        await page.waitForFunction(async () => {
          const { readBookEntry } = await import('/storage.js');
          const saved = await readBookEntry(new URLSearchParams(location.hash.slice(1)).get('book'));
          return saved?.chapter === 2 && saved.finished;
        });
        await page.reload();
        await page.waitForFunction(() => document.querySelector('#chapter-eta').textContent === 'Book complete');
        assert.match(await page.locator('#chapter-position').textContent(), / · 100%$/);
        assert.deepEqual(await page.evaluate(() => window.speechInputs), []);
        if (process.env.NARRATOR_RUN_OUT) {
          await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'web-book-complete-reopened-320.png') });
        }

        await page.selectOption('#chapter', '0');
        await setSleep('chapter');
        const beforeSearch = await page.evaluate(() => window.fakeContexts.length);
        await page.locator('#show-search').click();
        await page.locator('#search').fill('elephants dancing in moonlight');
        await page.locator('#results button').first().click();
        assert.equal(await page.locator('#chapter').inputValue(), '1');
        assert.match(await page.locator('.sentence.selected').textContent(), /elephants dancing in moonlight/);
        assert.equal(await page.locator('#play').textContent(), 'Pause');
        assert.equal(await page.locator('#sleep').inputValue(), 'chapter');
        assert.equal(await page.locator('#sleep-indicator').textContent(), '· Sleep');
        await page.waitForFunction(index => window.fakeContexts[index]?.gainEvents.some(event => event.value === 0), beforeSearch);
        await page.evaluate(index => {
          const output = window.fakeContexts[index];
          output.currentTime = output.gainEvents.find(event => event.value === 0).at;
        }, beforeSearch);
        await page.waitForFunction(() => document.querySelector('#status').textContent === 'Sleep timer finished.');
        assert.equal(await page.locator('#chapter').inputValue(), '1');
        assert.match(await page.locator('#chapter-position').textContent(), / · 100%$/);
        assert.equal(await page.locator('#play').textContent(), 'Play');
        assert.equal(await page.locator('#sleep').inputValue(), 'off');
        if (process.env.NARRATOR_RUN_OUT) {
          await page.screenshot({ path: join(process.env.NARRATOR_RUN_OUT, 'web-search-chapter-cutoff-320.png') });
        }
        console.log('PASS a cross-chapter search starts narration at the result and stops at the new chapter boundary');
      }
      if (aligned && armAfterQueue) {
        // If the browser cannot provide a gate, fail closed before speaking.
        await stopPlayback(page);
        await page.evaluate(() => { delete window.AudioContext.prototype.createGain; });
        await setSleep('chapter');
        await page.locator('#play').click();
        assert.equal(await page.locator('#status').textContent(), 'Chapter timer could not be applied; playback stopped.');
        assert.equal(await page.locator('#sleep').inputValue(), 'off');
        assert.equal(await page.locator('#play').textContent(), 'Play');
        assert.equal(await page.evaluate(() => window.fakeContexts.at(-1).state), 'closed');
      }
      await context.close();
    }
  }
  console.log('Web chapter sleep keeps 100% at the rendered cutoff, restores completion after reload and starts the next chapter on Play');
} finally { await browser.close(); }
