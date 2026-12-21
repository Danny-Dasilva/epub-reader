import { usePhonon } from './reader-test-controls.mjs';
// Reader-level follow behavior with controlled audio and alignment clocks.
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  const page = await browser.newPage({ viewport: { width: 800, height: 500 } });
  await usePhonon(page);
  await page.addInitScript(() => {
    window.contexts = [];
    window.AudioContext = class {
      constructor() { this.state = 'suspended'; this.currentTime = 0; this.destination = {}; this.scheduled = 0; window.contexts.push(this); }
      async resume() { this.state = 'running'; }
      async suspend() { this.state = 'suspended'; }
      async close() { this.state = 'closed'; }
      createBuffer(_channels, length, rate) { return { duration: length / rate, copyToChannel() {} }; }
      createBufferSource() { const owner = this; return { connect() {}, stop() {}, start() { owner.scheduled++; } }; }
    };
  });
  await page.route('https://reader.example/vendor/phonon-tts/index.js', route => route.fulfill({
    contentType: 'text/javascript', body: `export class PhononTTS {
      static async load() { return { sampleRate: 24000, stream() {
        return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } };
      } }; }
    }`,
  }));
  await page.route('https://reader.example/alignment-service.js', route => route.fulfill({
    contentType: 'text/javascript', body: `export class WordAlignmentClient {
      async prepare() {} async align(text) {
        const [first, second] = text;
        const encoder = new TextEncoder();
        const firstEnd = encoder.encode(first).length;
        if (!second) return [{sourceStart: 0, sourceEnd: firstEnd, startFrame: 0, endFrame: 24000}];
        return [{sourceStart: 0, sourceEnd: firstEnd, startFrame: 0, endFrame: 11000},
          {sourceStart: firstEnd, sourceEnd: encoder.encode(first + second).length, startFrame: 11000, endFrame: 24000}];
      } close() {}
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
  await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  await page.locator('#reader-options > summary').click(); await page.locator('#word-mode').check(); await page.locator('#reader-options > summary').click();
  await page.locator('#play').click();
  await page.waitForFunction(() => window.contexts[0]?.scheduled >= 1);
  // Put the selected sentence outside the viewport after the controls were used.
  await page.evaluate(() => { document.querySelector('#content').style.marginTop = '2000px'; window.scrollTo(0, 0); window.contexts[0].currentTime = 0.1; });
  await page.waitForFunction(() => CSS.highlights.has('narrator-spoken-word') && window.scrollY > 500);
  const first = await page.evaluate(() => window.scrollY);
  assert.ok(first > 500, 'playback follows the active word');
  const checkedPosition = page.locator('[name="follow-position"]:checked');
  assert.equal(await checkedPosition.inputValue(), 'center');
  for (const position of ['top', 'center']) {
    await page.evaluate(value => {
      document.querySelector(`[name="follow-position"][value="${value}"]`).click();
    }, position);
    const geometry = await page.evaluate(() => {
      const r = document.querySelector('.sentence.selected').getBoundingClientRect();
      const top = document.querySelector('.reader-header').getBoundingClientRect().bottom;
      const bottom = document.querySelector('#player-footer').getBoundingClientRect().top;
      return { top: r.top, height: r.height, areaTop: top, areaBottom: bottom, scrollY, maxScroll: document.documentElement.scrollHeight - innerHeight };
    });
    const expected = geometry.areaTop + (position === 'center' && geometry.height < geometry.areaBottom - geometry.areaTop
      ? (geometry.areaBottom - geometry.areaTop - geometry.height) / 2 : 0);
    assert.ok(Math.abs(geometry.top - expected) < 3, `${position}: ${JSON.stringify(geometry)}`);
    assert.equal(await page.evaluate(() => localStorage.getItem('narrator-web-follow-position')), position);
  }
  // Toggle from script to avoid Playwright scrolling the off-screen control.
  await page.evaluate(() => { const toggle = document.querySelector('#auto-scroll'); toggle.checked = false; toggle.dispatchEvent(new Event('change')); window.scrollTo(0, 0); window.contexts[0].currentTime = 0.6; });
  await page.waitForTimeout(100);
  assert.equal(await page.evaluate(() => window.scrollY), 0, 'disabled auto-scroll leaves manual position alone');
  await page.evaluate(() => { const toggle = document.querySelector('#auto-scroll'); toggle.checked = true; toggle.dispatchEvent(new Event('change')); });
  await page.waitForFunction(() => window.scrollY > 500);
  assert.equal(await page.evaluate(() => localStorage.getItem('narrator-web-auto-scroll')), 'on');
  // No input after this point: the next sentence is moved out of view and
  // its audio clock is advanced to exercise the next segment callback.
  await page.evaluate(() => {
    document.querySelector('#sentence-1').style.display = 'inline-block';
    document.querySelector('#sentence-1').style.marginTop = '1300px';
    window.contexts[0].currentTime = 1.1;
  });
  await page.waitForFunction(() => document.querySelector('#sentence-1.selected'));
  await page.waitForFunction(() => {
    const r = document.querySelector('#sentence-1').getBoundingClientRect();
    return r.top >= document.querySelector('.reader-header').getBoundingClientRect().bottom &&
      r.bottom <= document.querySelector('#player-footer').getBoundingClientRect().top;
  });
  // Manual reader scrolling suspends follow through the next sentence, then
  // playback follows again without changing the saved checkbox preference.
  await page.evaluate(mode => {
    window.scrollTo(0, 0);
    document.querySelector('#content').dispatchEvent(mode === 'touch'
      ? new Event('touchmove', { bubbles: true }) : new WheelEvent('wheel', { bubbles: true, deltaY: -120 }));
    window.contexts[0].currentTime = 2.1;
  }, process.env.FOLLOW_GESTURE ?? 'wheel');
  await page.waitForFunction(() => document.querySelector('#sentence-2.selected'));
  await page.waitForTimeout(200);
  assert.equal(await page.evaluate(() => window.scrollY), 0, 'manual scroll is respected through the next sentence');
  assert.equal(await page.locator('#auto-scroll').isChecked(), true, 'manual scroll does not change preference');
  await page.evaluate(() => { window.contexts[0].currentTime = 3.1; });
  await page.waitForFunction(() => Number(document.querySelector('.sentence.selected')?.id.split('-')[1]) >= 3 && window.scrollY > 500);
  // An advance inside the grace period still consumes the manual skip.
  await page.evaluate(() => {
    window.scrollTo(0, 0);
    document.querySelector('#content').dispatchEvent(new WheelEvent('wheel', { bubbles: true, deltaY: -120 }));
    document.querySelector('#play').click();
  });
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  await page.evaluate(() => {
    document.querySelector('#play').click();
    window.contexts[0].currentTime = 4.1;
  });
  await page.waitForFunction(() => document.querySelector('#sentence-4.selected'));
  assert.equal(await page.evaluate(() => window.scrollY), 0, 'an advance during resume grace is still skipped');
  await page.evaluate(() => { window.contexts[0].currentTime = 5.1; });
  await page.waitForFunction(() => document.querySelector('#sentence-5.selected') && window.scrollY > 500);
  // After the pause/resume grace period, the next sentence can follow again.
  // A new word in the current sentence must leave the viewport alone.
  await page.evaluate(() => {
    window.scrollTo(0, 0);
    document.querySelector('#content').dispatchEvent(new WheelEvent('wheel', { bubbles: true, deltaY: -120 }));
    document.querySelector('#play').click();
  });
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Resume');
  await page.evaluate(() => document.querySelector('#play').click());
  await page.waitForFunction(() => document.querySelector('#play').textContent === 'Pause');
  await page.waitForTimeout(2200);
  await page.evaluate(() => { window.contexts[0].currentTime = 5.65; });
  await page.waitForFunction(() => [...(CSS.highlights.get('narrator-spoken-word') ?? [])][0]?.startOffset > 0);
  assert.equal(await page.evaluate(() => window.scrollY), 0, 'resume leaves the current sentence alone');
  await page.evaluate(() => { window.contexts[0].currentTime = 6.1; });
  await page.waitForFunction(() => window.scrollY > 500);
  // Sentence follow must also work when word highlights are disabled.
  await page.evaluate(() => {
    document.querySelector('#stop').click();
    const word = document.querySelector('#word-mode'); word.checked = false; word.dispatchEvent(new Event('change'));
    window.scrollTo(0, 0);
    document.querySelector('#play').click();
  });
  await page.waitForFunction(() => window.contexts[1]?.scheduled > 0);
  await page.evaluate(() => { window.contexts[1].currentTime = 0.1; });
  await page.waitForFunction(() => window.scrollY > 500);
  assert.equal(await page.evaluate(() => CSS.highlights.has('narrator-spoken-word')), false);
  // Explicit chapter navigation stops playback and respects the preference;
  // disabling follow persists through a full page reload.
  await page.evaluate(() => {
    document.querySelector('[name="follow-position"][value="top"]').click();
    const toggle = document.querySelector('#auto-scroll');
    toggle.checked = false; toggle.dispatchEvent(new Event('change'));
    window.scrollTo(0, 0);
    const select = document.querySelector('#chapter');
    select.value = '1'; select.dispatchEvent(new Event('change'));
  });
  assert.equal(await page.locator('#play').textContent(), 'Play');
  assert.equal(await page.evaluate(() => window.scrollY), 0);
  await page.reload();
  assert.equal(await page.locator('#auto-scroll').isChecked(), false, 'manual override survives reload');
  assert.equal(await page.locator('#follow-position-row').evaluate(el => el.hidden), true);
  assert.equal(await checkedPosition.inputValue(), 'top', 'follow position survives reload');
  console.log('Web aligned narration auto-scroll, manual override and next sentence: passed');
} finally { await browser.close(); }
