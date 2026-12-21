// Real Leokani worker and reader UI with a deterministic fake audio clock.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile, mkdtemp, rm } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const root=dirname(fileURLToPath(import.meta.url));
const tmp=await mkdtemp(join(tmpdir(),'narrator-partial-ui-'));const epub=join(tmp,'partial.epub');
execFileSync('python3',['-c',String.raw`
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as source, zipfile.ZipFile(sys.argv[2],'w') as out:
 for item in source.infolist():
  data=source.read(item.filename)
  if item.filename=='OEBPS/chapter1.xhtml':
   data='<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Partial</title></head><body><p>Bad −5°C then good words.</p></body></html>'.encode()
  out.writestr(item,data)
`,join(root,'../../../e2e/fixtures/sample.epub'),epub]);
const server=createServer(async(req,res)=>{
 const path=decodeURIComponent(new URL(req.url,'http://localhost').pathname);
 if(path.includes('..'))return res.writeHead(400).end();
 const file=join(root,path==='/'?'index.html':path.slice(1));
 try{const data=await readFile(file);return res.writeHead(200,{'content-type':file.endsWith('.wasm')?'application/wasm':/\.m?js$/.test(file)?'text/javascript':file.endsWith('.json')?'application/json':'text/html'}).end(data)}catch{return res.writeHead(404).end()}
});
await new Promise((ok,fail)=>{server.once('error',fail);server.listen(0,'127.0.0.1',ok)});
let browser;
try{
 browser=await chromium.launch({headless:true,...(process.env.BENCH_CHROMIUM_PATH?{executablePath:process.env.BENCH_CHROMIUM_PATH}:{})});
 const page=await browser.newPage({viewport:{width:390,height:844}});
 await page.addInitScript(()=>{
  window.contexts=[];
  window.AudioContext=class {
   constructor(){this.state='suspended';this.currentTime=0;this.destination={};this.scheduled=0;window.contexts.push(this)}
   async resume(){this.state='running'} async suspend(){this.state='suspended'} async close(){this.state='closed'}
   createBuffer(_channels,length,rate){return {duration:length/rate,copyToChannel(){}}}
   createBufferSource(){const owner=this;return {connect(){},stop(){},start(){owner.scheduled++}}}
  };
 });
 await page.goto(`http://127.0.0.1:${server.address().port}/`);
 const timing=await page.evaluate(()=>new Promise((resolve,reject)=>{
  const worker=new Worker('./leokani.worker.js',{type:'module'});
  worker.onerror=e=>{worker.terminate();reject(Error(e.message))};
  worker.onmessage=({data})=>{worker.terminate();data.error?reject(Error(data.error)):resolve(data.timing)};
  worker.postMessage({id:1,text:'Bad −5°C then good words.',aligned:true});
 }));
 assert.match(timing.warning,/cannot be highlighted/);
 const bytes=new TextEncoder().encode('Bad −5°C then good words.');
 const words=timing.ranges.map(range=>({...range,text:new TextDecoder().decode(bytes.slice(range.sourceStart,range.sourceEnd))}));
 assert.deepEqual(words.map(word=>word.text),['Bad','then','good','words']);
 await page.locator('#file').setInputFiles(epub);
 await page.waitForFunction(()=>!document.querySelector('#play').disabled);
 await page.locator('#reader-options > summary').click();
 await page.locator('#voice').selectOption('leokani');
 await page.locator('#word-mode').check();
 await page.locator('#reader-options > summary').click();
 await page.locator('.sentence').filter({hasText:'Bad −5°C then good words.'}).click();
 await page.waitForFunction(()=>window.contexts[0]?.scheduled>0,null,{timeout:120000});
 const mark=async word=>{
  const range=words.find(item=>item.text===word);
  await page.evaluate(frame=>{window.contexts[0].currentTime=.05+frame/24000},Math.floor((range.startFrame+range.endFrame)/2));
  await page.waitForFunction(word=>CSS.highlights?.has('narrator-spoken-word') && [...CSS.highlights.get('narrator-spoken-word')].some(range=>range.toString()===word),word,{timeout:10000});
 };
 await mark('Bad');await page.screenshot({path:join(root,'../../benchmarks/results/leokani-web-partial/first-word.png')});
 await mark('words');await page.screenshot({path:join(root,'../../benchmarks/results/leokani-web-partial/last-word.png')});
 assert.match(await page.locator('#status').textContent(),/cannot be highlighted/);
 console.log('PASS real voice: both sides highlighted with incomplete warning at 390px');
}finally{await browser?.close();await new Promise(ok=>server.close(ok));await rm(tmp,{recursive:true,force:true})}
