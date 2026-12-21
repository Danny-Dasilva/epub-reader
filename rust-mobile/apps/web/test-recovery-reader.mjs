import { usePhonon } from './reader-test-controls.mjs';
// Browser recovery test: real reader/WASM, deterministic voice and audio clock.
import { chromium } from '@playwright/test';
import { readFile, mkdtemp, mkdir, rm } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const root = dirname(fileURLToPath(import.meta.url));
const tmp = await mkdtemp(join(tmpdir(), 'narrator-web-recovery-'));
const fixture = join(tmp, 'recovery.epub');
const real = process.env.RECOVERY_REAL_LEOKANI === '1';
const output = process.env.NARRATOR_RUN_OUT;
const realOutput = output ?? join(root, '../../benchmarks/results/web-error-recovery');
execFileSync('python3', ['-c', String.raw`
import sys, zipfile
source, target, real = sys.argv[1:]
bad1, bad2 = ('\ue000\ue001', '\ue000\ue001') if real == '1' else ('FAIL_MARK.', 'FAIL_END.')
chapters = {
'OEBPS/chapter1.xhtml':'<p>The first sentence ends here.</p><p>'+bad1+'</p>',
'OEBPS/chapter2.xhtml':'<p>Supplementary material.</p>',
'OEBPS/chapter3.xhtml':'<p>The final chapter starts here.</p><p>'+bad2+'</p>',
}
with zipfile.ZipFile(source) as original, zipfile.ZipFile(target, 'w') as out:
 for item in original.infolist():
  data=original.read(item.filename)
  if item.filename in chapters:
   data=('<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Chapter</title></head><body>'+chapters[item.filename]+'</body></html>').encode()
  if item.filename=='OEBPS/content.opf':
   data=data.replace(b'<itemref idref="ch2"',b'<itemref linear="no" idref="ch2"')
  out.writestr(item,data)
`, join(root, '../../../e2e/fixtures/sample.epub'), fixture, real ? '1' : '0']);
const browser = await chromium.launch({ headless: true, args: ['--autoplay-policy=no-user-gesture-required'], ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });

async function checkLandscapeRecovery(page, withAction) {
 await page.waitForFunction(() => document.querySelector('.chapter-timeline-summary').contains(document.querySelector('#chapter-queue')));
 const geometry = await page.evaluate(() => {
  const track = document.querySelector('#chapter-track');
  const player = document.querySelector('#player-footer');
  const recovery = document.querySelector('#playback-recovery');
  const action = recovery.querySelector('button');
  const rect = element => element.getBoundingClientRect().toJSON();
  const reachable = element => {
   const { left, top, width, height } = rect(element);
   return element.contains(document.elementFromPoint(left + width / 2, top + height / 2));
  };
  const controls = [...player.querySelectorAll('.transport > button, .transport #reader-options > summary')];
  return {
   header: rect(document.querySelector('.reader-header')), player: rect(player),
   track: rect(track), trackReachable: reachable(track), queue: rect(document.querySelector('#chapter-queue')),
   recovery: rect(recovery), action: action && rect(action), actionReachable: action && reachable(action),
   status: rect(document.querySelector('#status')),
   controls: controls.map(rect),
  };
 });
 const { header, player, track, trackReachable, queue, recovery, action, actionReachable, status, controls } = geometry;
 assert.ok(track.height >= 44 && trackReachable && queue.height > 0 && queue.top >= track.bottom &&
   queue.bottom < controls[0].top, JSON.stringify(geometry));
 assert.equal(controls.length, 7);
 assert.ok(controls.every(control => control.top === controls[0].top && control.bottom <= 210 &&
   control.width >= 44 && control.height >= 44), JSON.stringify(geometry));
 assert.ok(recovery.height > 0 && recovery.top >= header.bottom && recovery.bottom <= 210 &&
   recovery.left >= 0 && recovery.right < player.left, JSON.stringify(geometry));
 assert.equal(status.height, 1, 'the live status remains in the document without drawing a second visible recovery message');
 if (withAction) {
  assert.ok(action && actionReachable && action.width >= 44 && action.height >= 44 &&
    action.top >= recovery.top && action.bottom <= recovery.bottom, JSON.stringify(geometry));
 } else assert.equal(action, null);
}

async function checkFailedTrack(page) {
 const track = page.locator('#chapter-track');
 const committed = await track.getAttribute('aria-valuetext');
 const selected = Number(await track.inputValue());
 const total = Number(await track.getAttribute('max'));
 const bounds = await track.boundingBox();
 const x = bounds.x + bounds.width * (selected - .5) / total;
 const y = bounds.y + bounds.height / 2;
 await page.mouse.move(x, y);
 assert.equal(await page.locator('#chapter-hover').textContent(), `Could not speak · ${selected}/${total}`);
 assert.match(committed, new RegExp(`Sentence ${selected} could not be spoken`));
 assert.match(await track.evaluate(element => element.style.getPropertyValue('--timeline-background')), /var\(--timeline-unavailable\)/);
 assert.equal(await page.locator('#chapter-marker.failed').count(), 1);
 assert.equal(await page.locator('.sentence.selected.audio-failed').count(), 1);
 await page.mouse.down();
 assert.equal(await page.locator('#chapter-preview-state').textContent(), 'Could not speak');
 await page.keyboard.press('Escape');
 await page.mouse.up();
 assert.equal(await track.getAttribute('aria-valuetext'), committed);
 assert.equal(await track.inputValue(), String(selected));
 assert.equal(await page.locator('#play').getAttribute('aria-label'), 'Play');
}

try {
 for (const aligned of [false, true]) {
  const page=await browser.newPage({hasTouch: true});
  await usePhonon(page);
  page.on('pageerror', error => console.error('PAGE ERROR', error.message));
  await page.route('https://reader.example/**', async route => {
   const path=new URL(route.request().url()).pathname;
   if(!real && path==='/vendor/phonon-tts/index.js') return route.fulfill({status:200,contentType:'text/javascript',body:`
    export class PhononTTS { static async load() { return { sampleRate:24000, stream(text, options={}) { return { cancel(){}, async *[Symbol.asyncIterator]() {
     if(text.includes('FAIL_')) { if(window.partialSynthesis) yield new Float32Array(12000).fill(0.05); throw new Error('no pronounceable text'); }
     yield new Float32Array(12000).fill(0.05);
    } }; } }; } }`});
   if(!real && path==='/alignment-service.js') return route.fulfill({status:200,contentType:'text/javascript',body:`
    export class WordAlignmentClient { async prepare() {} async align(text) { return [{ sourceStart:0, sourceEnd:3, startFrame:0, endFrame:1000 }]; } close() {} }`});
   const file=path==='/'?'index.html':path.slice(1);
   if(file.includes('..')) return route.abort();
   try{return route.fulfill({status:200,contentType:file.endsWith('.wasm')?'application/wasm':/\.m?js$/.test(file)?'text/javascript':file.endsWith('.html')?'text/html':file.endsWith('.json')?'application/json':'application/octet-stream',body:await readFile(join(root,file))});}
   catch{return route.fulfill({status:404});}
  });
  await page.goto('https://reader.example/');
  await page.locator('#file').setInputFiles(fixture);
  await page.waitForFunction(() => !document.querySelector('#play').disabled);
  if(real){await page.locator('#reader-options > summary').click();await page.locator('#voice').selectOption('leokani');await page.locator('#reader-options > summary').click();}
  if(aligned){await page.locator('#reader-options > summary').click();await page.locator('#word-mode').check();await page.locator('#reader-options > summary').click();}
  await page.locator('#play').click();
  const skip=page.getByRole('button',{name:'Skip sentence and continue'});
  try { await skip.waitFor({timeout: real ? 45000 : 15000}); }
  catch (error) {
   console.error('Recovery unavailable:', await page.locator('#status').textContent(), 'selection:', await page.locator('.sentence.selected').textContent());
   throw error;
  }
  assert.equal(await page.locator('#status').textContent(),'A sentence could not be spoken.');
  assert.doesNotMatch(await page.locator('#chapter-queue').textContent(), /Loading .*voice/);
  assert.match(await page.locator('.sentence.selected').textContent(),real?/\ue000\ue001/:/FAIL_MARK/);
  assert.equal(await page.locator('.sentence.audio-played:not(.selected)').first().evaluate(el=>getComputedStyle(el).opacity),'1');
  if(real && aligned){
   await mkdir(realOutput,{recursive:true});
   await page.screenshot({path:join(realOutput,'first-error.png')});
   await page.setViewportSize({width:390,height:844});
   assert.equal(await skip.isVisible(),true);
   const bounds=await skip.boundingBox();
   assert.ok(bounds && bounds.y>=0 && bounds.y+bounds.height<=844, 'recovery action must remain in the mobile viewport');
   await page.screenshot({path:join(realOutput,'mobile-error.png')});
  }
  await page.setViewportSize({width: 640, height: 210});
  await page.evaluate(() => { document.documentElement.style.fontSize = '175%'; });
  await checkLandscapeRecovery(page, true);
  await checkFailedTrack(page);
  if (output) await page.screenshot({path: join(output, `landscape-recovery-${real ? 'leokani' : 'phonon'}-${aligned ? 'aligned' : 'unaligned'}.png`)});
  if(!real && !aligned){
   await page.locator('#reader-options > summary').click();
   await page.locator('#sleep').selectOption('chapter');
   await page.locator('#reader-options > summary').click();
   await skip.tap();
   assert.equal(await page.locator('#chapter').inputValue(),'2');
   assert.equal(await page.locator('#play').textContent(),'Play');
   assert.equal(await page.locator('#status').textContent(),'Sleep timer finished.');
   await page.locator('#chapter').selectOption('0');
   await page.locator('#play').click();
   await skip.waitFor({timeout:15000});
  }
  await page.evaluate(()=>{window.oldRecovery=document.querySelector('#playback-recovery button');});
  await skip.tap();
  await page.waitForFunction(() => document.querySelector('#chapter').value==='2' && document.querySelector('#status').textContent==='A sentence could not be spoken.' && document.querySelector('#play').textContent==='Play',null,{timeout:120000});
  assert.match(await page.locator('.sentence.selected').textContent(),real?/\ue000\ue001/:/FAIL_END/);
  assert.equal(await skip.count(),0);
  await checkLandscapeRecovery(page, false);
  await checkFailedTrack(page);
  if(real && aligned) await page.screenshot({path:join(realOutput,'final-error.png')});
  await page.waitForFunction(async()=>{
   const db=await new Promise((resolve,reject)=>{const r=indexedDB.open('narrator-rust-web');r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error)});
   const rows=await new Promise((resolve,reject)=>{const r=db.transaction('books').objectStore('books').getAll();r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error)});
   return rows.length===1 && rows[0].chapter===2 && rows[0].sentence===1;
  });
  await page.evaluate(()=>window.oldRecovery.click());
  await page.waitForTimeout(300);
  assert.equal(await page.locator('#play').textContent(),'Play');
  assert.equal(await page.locator('#chapter').inputValue(),'2');
  if(!real){
   await page.evaluate(()=>{window.partialSynthesis=true;});
   await page.locator('#play').click();
   await page.waitForFunction(()=>document.querySelector('#status').textContent.startsWith('Playback failed:'),null,{timeout:15000});
   assert.equal(await skip.count(),0,'partial sentence audio must not offer unpronounceable recovery');
  }
  console.log(`PASS ${aligned?'aligned':'unaligned'}: short-landscape timeline, failed hover and seek, touch recovery, saved final failure, stale action`);
  await page.close();
 }
} finally { await browser.close(); await rm(tmp,{recursive:true,force:true}); }
