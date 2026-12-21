import { usePhonon } from './reader-test-controls.mjs';
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = dirname(fileURLToPath(import.meta.url));
const output = process.env.NARRATOR_RUN_OUT ?? join(root, '../../benchmarks/results/web-timeline');
const browser = await chromium.launch({ headless: true,
  ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
try {
  for (const [width, height] of [[320, 568], [375, 667], [800, 800]]) {
    const page = await browser.newPage({ viewport: { width, height } });
    await usePhonon(page);
    await page.route('https://reader.example/**', async route => {
      const path = new URL(route.request().url()).pathname;
      if (path === '/vendor/phonon-tts/index.js') return route.fulfill({
        contentType: 'text/javascript', body: `export class PhononTTS { static async load() {
          return { sampleRate: 24000, stream() { return { cancel() {}, async *[Symbol.asyncIterator]() { yield new Float32Array(24000); } }; } };
        } }`,
      });
      const file = path === '/' ? 'index.html' : path.slice(1);
      if (file.includes('..')) return route.abort();
      try {
        const type = file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html';
        await route.fulfill({ status: 200, contentType: type, body: await readFile(join(root, file)) });
      } catch { await route.fulfill({ status: 404 }); }
    });
    await page.goto('https://reader.example/');
    assert.equal(await page.locator('#player-footer').isVisible(), false);
    assert.equal(await page.locator('.header-row > #reader-options > summary').isVisible(), true);
    await page.locator('#file').setInputFiles(join(root, '../../../e2e/fixtures/sample.epub'));
    await page.waitForFunction(() => !document.querySelector('#play').disabled);
    assert.equal(await page.locator('#player-footer').isVisible(), true);
    const chapterDetails = page.locator('.chapter-details');
    const detailsBody = page.locator('#chapter-details-body');
    const chapterStats = page.locator('#chapter-stats');
    assert.equal(await chapterDetails.evaluate(el => el.open), false);
    await page.waitForFunction(() => document.querySelector('#chapter-queue').textContent === '13 ready' && document.querySelector('#voice-loading').hidden);
    const header = await page.evaluate(() => {
      const bounds = selector => document.querySelector(selector).getBoundingClientRect().toJSON();
      const style = getComputedStyle(document.querySelector('.reader-header'));
      return { row: bounds('.header-row'), back: bounds('#show-library'), chapter: bounds('#chapter'),
        search: bounds('#show-search'), backIcon: bounds('#show-library .header-icon'),
        searchIcon: bounds('#show-search .header-icon'), border: style.borderBottomColor, background: style.backgroundColor };
    });
    assert.equal(header.border, 'rgb(38, 38, 38)');
    assert.equal(header.background, 'rgb(10, 10, 10)');
    assert.equal(header.back.width, 48);
    assert.equal(header.search.width, 48);
    assert.ok(header.back.height >= 48 && header.search.height >= 48 && header.backIcon.width > 0 && header.searchIcon.width > 0);
    assert.equal(header.back.left - header.row.left, 16);
    assert.equal(header.row.right - header.search.right, 16);
    assert.ok(Math.abs((header.chapter.left + header.chapter.right) - (header.row.left + header.row.right)) < 1);
    assert.deepEqual(await page.locator('#play').evaluate(button => {
      const glyph = getComputedStyle(button, '::before');
      return [glyph.display, glyph.width, glyph.visibility, button.getAttribute('aria-label')];
    }), ['block', '14px', 'visible', 'Play']);
    if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(output, `reader-header-${width}.png`) });
    const searchButton = page.locator('#show-search');
    await searchButton.click();
    assert.equal(await searchButton.getAttribute('aria-expanded'), 'true');
    assert.equal(await page.locator('#book-search').isVisible(), true);
    assert.equal(await searchButton.locator('.header-icon').evaluate(el => getComputedStyle(el, '::before').width), '14px');
    await searchButton.click();
    assert.equal(await searchButton.getAttribute('aria-expanded'), 'false');
    assert.equal(await page.locator('#book-search').isHidden(), true);
    assert.equal(await page.evaluate(() => document.activeElement.id), 'show-search');
    for (const stat of ['#chapter-passed', '#chapter-tts', '#book-position', '#chapter-remaining', '#chapter-time']) {
      assert.equal(await page.locator(stat).isVisible(), width >= 768, `${stat} at ${width}px with details closed`);
    }
    if (width === 800) {
      await page.setViewportSize({ width, height: 700 });
      await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
      const primaryReadout = await page.evaluate(() => {
        const rect = selector => document.querySelector(selector).getBoundingClientRect().toJSON();
        return { position: rect('#chapter-position'), queue: rect('#chapter-queue'), controls: rect('.transport') };
      });
      assert.ok(primaryReadout.position.bottom <= primaryReadout.controls.top &&
        primaryReadout.queue.bottom <= primaryReadout.controls.top, JSON.stringify(primaryReadout));
      await page.evaluate(() => { document.documentElement.style.removeProperty('font-size'); });
      await page.setViewportSize({ width, height });
    }
    const geometry = await page.evaluate(() => {
      const footer = document.querySelector('#player-footer').getBoundingClientRect();
      const content = document.querySelector('#content').getBoundingClientRect();
      const summary = document.querySelector('.chapter-timeline-summary').getBoundingClientRect();
      const eta = document.querySelector('#chapter-eta').getBoundingClientRect();
      const controls = [...document.querySelectorAll('.transport > :is(button,select), .transport > #reader-options > summary')].map(el => el.getBoundingClientRect());
      return { footer: { top: footer.top, bottom: footer.bottom }, contentTop: content.top,
        summaryHeight: summary.height, etaVisible: eta.width > 0 && eta.y >= summary.y && eta.bottom <= summary.bottom,
        controls: controls.map(r => ({ left: r.left, right: r.right, top: r.top, bottom: r.bottom })), scrollWidth: document.documentElement.scrollWidth,
        overflowing: [...document.querySelectorAll('body *')].filter(el => el.getBoundingClientRect().right > innerWidth + 1).map(el => `${el.tagName}#${el.id}.${el.className}`) };
    });
    assert.ok(geometry.footer.bottom <= height && geometry.footer.top > geometry.contentTop + 80, JSON.stringify(geometry));
    assert.equal(geometry.controls.length, 7);
    assert.ok(geometry.controls.every(r => r.left >= 0 && r.right <= width && r.top >= geometry.footer.top &&
      r.bottom <= height && r.right - r.left >= 44 && r.bottom - r.top >= 44), JSON.stringify(geometry));
    assert.ok(geometry.etaVisible && geometry.summaryHeight >= 44, JSON.stringify(geometry));
    assert.equal(geometry.scrollWidth, width, `no horizontal page overflow: ${geometry.overflowing.join(', ')}`);
    await page.locator('.chapter-details > summary').click();
    const expanded = await page.evaluate(() => {
      const footer = document.querySelector('#player-footer').getBoundingClientRect();
      const play = document.querySelector('#play').getBoundingClientRect();
      const track = document.querySelector('#chapter-track').getBoundingClientRect();
      const summary = document.querySelector('.chapter-timeline-summary').getBoundingClientRect();
      return { footerTop: footer.top, footerBottom: footer.bottom, playTop: play.top, playBottom: play.bottom,
        trackTop: track.top, trackBottom: track.bottom, summaryTop: summary.top, summaryBottom: summary.bottom };
    });
    assert.ok(expanded.playTop >= expanded.footerTop && expanded.playBottom <= height &&
      expanded.trackTop >= expanded.footerTop && expanded.trackBottom <= expanded.summaryTop &&
      expanded.summaryBottom <= expanded.playTop, JSON.stringify(expanded));
    await detailsBody.evaluate(el => {
      const target = document.querySelector('#narration-remaining');
      el.scrollTop += target.getBoundingClientRect().top - el.getBoundingClientRect().top;
    });
    const scrolled = await page.evaluate(() => {
      const area = document.querySelector('#chapter-details-body').getBoundingClientRect();
      const last = document.querySelector('#narration-remaining').getBoundingClientRect();
      return { areaTop: area.top, areaBottom: area.bottom, lastTop: last.top, lastBottom: last.bottom };
    });
    assert.ok(scrolled.lastTop >= scrolled.areaTop - 1 && scrolled.lastBottom <= scrolled.areaBottom + 1, JSON.stringify(scrolled));
    const position = await page.locator('#chapter-position').textContent();
    await detailsBody.focus();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('End');
    await page.waitForFunction(() => {
      const el = document.querySelector('#chapter-details-body');
      return el.scrollHeight - el.clientHeight - el.scrollTop <= 1;
    });
    assert.equal(await page.locator('#chapter-position').textContent(), position);
    const bottom = await page.evaluate(() => {
      const area = document.querySelector('#chapter-details-body').getBoundingClientRect();
      const key = document.querySelector('.timeline-key span:last-child').getBoundingClientRect();
      const track = document.querySelector('#chapter-track').getBoundingClientRect();
      const summary = document.querySelector('.chapter-timeline-summary').getBoundingClientRect();
      return { areaTop: area.top, areaBottom: area.bottom, keyTop: key.top, keyBottom: key.bottom,
        trackTop: track.top, trackBottom: track.bottom, summaryTop: summary.top, summaryBottom: summary.bottom };
    });
    assert.ok(bottom.keyTop >= bottom.areaTop && bottom.keyBottom <= bottom.areaBottom + 1, JSON.stringify(bottom));
    for (const field of ['trackTop', 'trackBottom', 'summaryTop', 'summaryBottom']) {
      assert.equal(bottom[field], expanded[field], `${width}px: ${field} moved when scrolling Details`);
    }
    if (process.env.NARRATOR_RUN_OUT && width === 320) await page.screenshot({ path: join(output, 'details-scrolled-320.png') });
    await page.locator('.chapter-details > summary').click();
    if (width === 800) {
      const summary = chapterDetails.locator('summary');
      const statsBeforeResize = await chapterStats.textContent();
      await page.setViewportSize({ width: 767, height });
      await chapterStats.waitFor({ state: 'hidden' });
      assert.equal(await chapterDetails.evaluate(el => el.open), false);
      await summary.focus();
      await page.keyboard.press('Enter');
      await chapterStats.waitFor({ state: 'visible' });
      assert.equal(await chapterDetails.evaluate(el => el.open), true);
      await page.setViewportSize({ width: 768, height });
      await page.waitForFunction(() => document.querySelector('#chapter-stats').parentElement.id === 'chapter-timeline');
      assert.equal(await chapterDetails.evaluate(el => el.open), true);
      assert.equal(await chapterStats.textContent(), statsBeforeResize);
      assert.equal(await summary.evaluate(el => el === document.activeElement), true);
      await page.keyboard.press('Space');
      assert.equal(await chapterDetails.evaluate(el => el.open), false);
      assert.equal(await chapterStats.isVisible(), true);
      assert.equal(await page.locator('.timeline-key').isHidden(), true);
    }
    if (width === 320) {
      await page.setViewportSize({ width, height: 640 });
      await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
      const transport = page.getByRole('group', { name: 'Playback controls' });
      const speed = transport.getByRole('button', { name: /^Playback speed,/ });
      const menu = page.getByRole('group', { name: 'Playback speeds' });
      const trackBeforeSpeed = await page.locator('#chapter-track').boundingBox();
      const marker = await page.locator('#chapter-marker').boundingBox();
      assert.ok(trackBeforeSpeed.height >= 44);
      assert.equal(marker.width, 5);
      assert.equal(marker.height, 16);
      assert.equal(marker.y + marker.height / 2, trackBeforeSpeed.y + trackBeforeSpeed.height / 2);
      assert.equal(await speed.textContent(), '1×');
      await speed.focus();
      const track = page.locator('#chapter-track');
      const positionBeforeShortcuts = await track.inputValue();
      const queueBeforeShortcuts = await page.locator('#chapter-queue').textContent();
      await page.keyboard.press('BracketRight');
      assert.equal(await speed.textContent(), '1.25×');
      await page.keyboard.press('BracketLeft');
      assert.equal(await speed.textContent(), '1×');
      const volume = page.locator('#volume');
      const volumeBefore = await volume.inputValue();
      await page.keyboard.press('m');
      assert.equal(await volume.inputValue(), '0');
      await page.keyboard.press('m');
      assert.equal(await volume.inputValue(), volumeBefore);
      await page.keyboard.press('t');
      assert.equal(await page.locator('html').getAttribute('data-theme'), 'sepia');
      await page.keyboard.press('t');
      await page.keyboard.press('t');
      assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark');
      assert.equal(await speed.evaluate(el => el === document.activeElement), true);
      assert.equal(await track.inputValue(), positionBeforeShortcuts);
      assert.equal(await page.locator('#chapter-queue').textContent(), queueBeforeShortcuts);
      await page.keyboard.press('ArrowDown');
      const current = menu.getByRole('button', { name: '1×', exact: true });
      await current.waitFor();
      await page.keyboard.press('BracketRight');
      assert.equal(await speed.textContent(), '1×');
      assert.equal(await current.getAttribute('aria-pressed'), 'true');
      assert.equal(await current.evaluate(el => el === document.activeElement), true);
      const menuBox = await menu.boundingBox();
      const speedFooter = await page.locator('#player-footer').boundingBox();
      assert.ok(menuBox.x >= 0 && menuBox.x + menuBox.width <= 320 && menuBox.y >= 0 && menuBox.y + menuBox.height < speedFooter.y);
      const choices = await menu.getByRole('button').evaluateAll(items => items.map(item => item.getBoundingClientRect().toJSON()));
      assert.equal(choices.length, 6);
      assert.ok(choices.every(choice => choice.width >= 44 && choice.height >= 44), JSON.stringify(choices));
      assert.deepEqual(await page.locator('#chapter-track').boundingBox(), trackBeforeSpeed);
      if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(output, 'speed-menu-320-large-text.png') });
      await page.keyboard.press('ArrowUp');
      await page.keyboard.press('Enter');
      assert.equal(await speed.textContent(), '1.25×');
      assert.equal(await speed.evaluate(el => el === document.activeElement), true);
      await page.keyboard.press('Space');
      await menu.waitFor();
      await page.keyboard.press('Home');
      await page.keyboard.press('Escape');
      assert.equal(await menu.isHidden(), true);
      assert.equal(await speed.textContent(), '1.25×');
      assert.equal(await speed.evaluate(el => el === document.activeElement), true);
      await speed.click();
      await menu.waitFor();
      await transport.locator('#reader-options > summary').click();
      assert.equal(await menu.isHidden(), true);
      await page.keyboard.press('Escape');
      assert.equal(await page.locator('#reader-options').evaluate(el => el.open), false);
      await page.locator('#show-search').click();
      await page.keyboard.type(']mt');
      assert.equal(await page.locator('#search').inputValue(), ']mt');
      assert.equal(await speed.textContent(), '1.25×');
      assert.equal(await volume.inputValue(), volumeBefore);
      assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark');
      await page.keyboard.press('Escape');
      assert.equal(await page.locator('#book-search').isHidden(), true);
      console.log('Focused playback shortcuts preserve chapter position, readiness and focus, and search still accepts the same keys');
      const targets = await transport.locator(':scope > :is(button,select), :scope > #reader-options > summary').evaluateAll(elements => elements.map(el => {
        const { left, right, top, bottom, width, height } = el.getBoundingClientRect();
        return { left, right, top, bottom, width, height };
      }));
      assert.ok(targets.every(r => r.width >= 44 && r.height >= 44 && r.left >= 0 && r.right <= 320 &&
        r.top === targets[0].top && r.bottom <= 640), JSON.stringify(targets));
      await speed.blur();
      if (process.env.NARRATOR_RUN_OUT) await page.screenshot({ path: join(output, 'transport-320-large-text.png') });
      await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
      await page.setViewportSize({ width, height });
    }
    const settings = page.locator('.transport > #reader-options > summary');
    await settings.click();
    await page.waitForFunction(() => {
      const panel = document.querySelector('.transport .settings-panel').getBoundingClientRect();
      const footer = document.querySelector('#player-footer').getBoundingClientRect();
      return panel.height > 0 && panel.top >= 0 && panel.bottom < footer.top;
    });
    const panel = await page.locator('.transport .settings-panel').boundingBox();
    const footer = await page.locator('#player-footer').boundingBox();
    assert.ok(panel && footer && panel.y >= 0 && panel.y + panel.height < footer.y, JSON.stringify({ panel, footer }));
    const positions = page.getByRole('group', { name: 'Auto-scroll position' });
    await positions.scrollIntoViewIfNeeded();
    const top = positions.getByRole('radio', { name: 'Top', exact: true });
    const center = positions.getByRole('radio', { name: 'Center', exact: true });
    for (const choice of [top, center]) {
      const box = await choice.boundingBox();
      assert.ok(box && box.width >= 44 && box.height >= 44 && box.x >= 0 && box.x + box.width <= width && box.y >= 0 && box.y + box.height <= height,
        `follow position target outside viewport or below 44 px: ${JSON.stringify(box)}`);
    }
    await top.click();
    assert.equal(await top.isChecked(), true);
    await page.keyboard.press('ArrowRight');
    assert.equal(await center.isChecked(), true);
    if (width === 375) await page.screenshot({ path: join(output, 'follow-settings-375.png') });
    const speedSettings = page.getByRole('group', { name: 'Playback speed', exact: true });
    assert.equal(await speedSettings.getByRole('button').count(), 6);
    await speedSettings.getByRole('button', { name: '0.75×', exact: true }).click();
    assert.equal(await speedSettings.getByRole('button', { name: '0.75×', exact: true }).getAttribute('aria-pressed'), 'true');
    assert.equal(await page.locator('#playback-rate').textContent(), '0.75×');
    assert.equal(await page.locator('#reader-options').evaluate(el => el.open), true);
    if (process.env.NARRATOR_RUN_OUT && width === 375) await page.screenshot({ path: join(output, 'speed-settings-375.png') });
    await page.locator('#sleep').selectOption('5');
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('#reader-options').evaluate(el => el.open), false);
    assert.equal(await settings.evaluate(el => el === document.activeElement), true);
    assert.match(await page.locator('#sleep-indicator').textContent(), /Sleep/);
    assert.equal(await page.locator('#reader-options > summary').getAttribute('aria-label'), 'Settings. Sleep timer active');
    if (width === 375) await page.screenshot({ path: join(output, 'responsive-375.png') });
    await page.close();
  }
  console.log('Web reader responsive layout, settings and transport bounds: passed');
} finally { await browser.close(); }
