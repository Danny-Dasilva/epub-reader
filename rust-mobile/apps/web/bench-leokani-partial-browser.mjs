// Warm frontend-only comparison; host Chromium/WASM, not a mobile benchmark.
import { chromium } from '@playwright/test';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const root=dirname(fileURLToPath(import.meta.url));
const previous=join(root,'../../benchmarks/results/leokani-web-partial/frontend-v14.mjs');
const server=createServer(async(req,res)=>{
 const path=decodeURIComponent(new URL(req.url,'http://localhost').pathname);
 if(path.includes('..'))return res.writeHead(400).end();
 if(path==='/__test')return res.writeHead(200,{'content-type':'text/html'}).end('<!doctype html>');
 const file=path==='/old-frontend.mjs'?previous:join(root,path.slice(1));
 try {const bytes=await readFile(file);return res.writeHead(200,{'content-type':file.endsWith('.wasm')?'application/wasm':/\.m?js$/.test(file)?'text/javascript':'application/octet-stream'}).end(bytes);}
 catch{return res.writeHead(404).end();}
});
await new Promise((ok,fail)=>{server.once('error',fail);server.listen(0,'127.0.0.1',ok)});
let browser;
try{
 browser=await chromium.launch({headless:true,...(process.env.BENCH_CHROMIUM_PATH?{executablePath:process.env.BENCH_CHROMIUM_PATH}:{})});
 const page=await browser.newPage();await page.goto(`http://127.0.0.1:${server.address().port}/__test`);
 const result=await page.evaluate(async()=>{
  const {default:createEspeak}=await import('./vendor/leokani/espeak-probe.mjs');
  const oldModule=await import('./old-frontend.mjs');const newModule=await import('./vendor/leokani/frontend.mjs');
  const engine=await createEspeak();const old=oldModule.createFrontend(engine);const current=newModule.createFrontend(engine);
  const cases=[['complete','The ocean rolls gently.'],['partial','The temperature fell to −5°C.'],
    ['bounded_32_splits',`${'word '.repeat(32)}−5°C.`],['bounded_middle',`${'word '.repeat(16)}−5°C ${'word '.repeat(16)}`]];
  const rows=[];
  for(const [name,text] of cases){
   const a=old(text),b=current(text);
   if(a.phonemes!==b.phonemes)throw Error('phoneme mismatch');
   for(const [version,frontend] of [['old',old],['new',current]]){
    for(let i=0;i<5;i++)frontend(text);
    const samples=[];let mapping;
    for(let i=0;i<100;i++){const t=performance.now();mapping=frontend(text);samples.push((performance.now()-t)*1000)}
    samples.sort((a,b)=>a-b);
    rows.push({name,version,iterations:samples.length,mapped_spans:mapping.provenance?.length??0,median_us:Math.round(samples[50]),p95_us:Math.round(samples[95]),max_us:Math.round(samples[99])});
   }
  }
  return rows;
 });
 const middle=result.filter(x=>x.name==='bounded_middle');
 assert.equal(middle[0].mapped_spans,16);assert.equal(middle[1].mapped_spans,32);
 console.log(JSON.stringify(result,null,2));
}finally{await browser?.close();await new Promise(ok=>server.close(ok));}
