// Exploratory Android WebView measurement; this is not a Chrome/CDP trial.
// The caller controls the isolated WebView package and ADB forwarding.
import { readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { performance } from 'node:perf_hooks';

const endpoint = process.env.PROBE_CDP || 'http://127.0.0.1:9223';
const url = process.env.PROBE_URL || 'http://127.0.0.1:3417/';
const fixture = process.argv[2] || 'e2e/fixtures/sample.epub';
const input = await readFile(fixture);
const targets = await (await fetch(`${endpoint}/json/list`)).json();
const target = targets.find(item => item.type === 'page');
if (!target?.webSocketDebuggerUrl) throw new Error('no WebView page target');
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = reject; });
let sequence = 0;
const pending = new Map();
const eventListeners = new Map();
ws.onmessage = ({data}) => {
  const m = JSON.parse(data);
  if (!m.id) {
    const listener = eventListeners.get(m.method);
    if (listener) { eventListeners.delete(m.method); listener(m.params); }
    return;
  }
  const handlers = pending.get(m.id);
  if (!handlers) return;
  pending.delete(m.id);
  if (m.error) handlers.reject(new Error(`${m.error.code}: ${m.error.message}`));
  else handlers.resolve(m.result);
};
function call(method, params = {}) {
  const id = ++sequence;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => { pending.delete(id); reject(new Error(`${method} timed out`)); }, 180_000);
    pending.set(id, { resolve: value => { clearTimeout(timer); resolve(value); }, reject: error => { clearTimeout(timer); reject(error); } });
    ws.send(JSON.stringify({id, method, params}));
  });
}
async function evaluate(expression, timeout = 180_000) {
  const result = await call('Runtime.evaluate', {expression, awaitPromise: true, returnByValue: true, userGesture: true, timeout});
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text);
  return result.result.value;
}
async function wait(expression, timeout = 180_000) {
  const until = performance.now() + timeout;
  while (performance.now() < until) {
    try { if (await evaluate(expression, 10_000)) return; } catch (error) {
      if (!/context was destroyed|Cannot find context|not found/i.test(error.message)) throw error;
    }
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  throw new Error(`timeout: ${expression}`);
}
const hook = `(() => {
  const OriginalWorker = window.Worker;
  window.__benchTtsEvents = []; window.__benchWorkers = [];
  let workerId = 0;
  window.Worker = class extends OriginalWorker {
    constructor(...args) {
      super(...args); window.__benchWorkers.push(this);
      window.__benchMakeWorker = () => new OriginalWorker(...args);
      const id = workerId++;
      this.addEventListener('message', ({data}) => {
        if (!data || !['ready','chunk','complete','error'].includes(data.type)) return;
        window.__benchTtsEvents.push({direction:'in', worker:id, type:data.type, id:data.id ?? null,
          at:performance.now(), backend:data.backend ?? null, samples:data.audio?.length ?? data.wav?.length ?? null,
          sampleRate:data.sampleRate ?? null, duration:data.duration ?? null, error:data.message ?? null});
      });
      const post = this.postMessage.bind(this);
      this.postMessage = (message,...rest) => {
        if (['init','synthesize','synthesizeStreaming'].includes(message?.type)) {
          if (message.type === 'init') window.__benchWorkerInit = structuredClone(message);
          window.__benchTtsEvents.push({direction:'out',worker:id,type:message.type,id:message.id ?? null,
            at:performance.now(),text:message.text ?? null});
        }
        return post(message,...rest);
      };
    }
  };
})();`;
try {
  await call('Page.enable'); await call('Runtime.enable');
  await call('Page.addScriptToEvaluateOnNewDocument', {source: hook});
  const nav = performance.now();
  // Do not accept the old document's file input while navigation is still
  // replacing it. The load event belongs to the top-level page.
  const loaded = new Promise((resolve, reject) => {
    const timer = setTimeout(() => { eventListeners.delete('Page.loadEventFired'); reject(new Error('page load timed out')); }, 90_000);
    eventListeners.set('Page.loadEventFired', () => { clearTimeout(timer); resolve(); });
  });
  await call('Page.navigate', {url});
  await loaded;
  await wait(`document.readyState !== 'loading' && !!document.querySelector('input[type=file]')`, 90_000);
  const navigationToFileInputReadyMs = performance.now() - nav;
  const started = performance.now();
  const base64 = input.toString('base64');
  await evaluate(`(() => { const input=document.querySelector('input[type=file]');
    const raw=atob(${JSON.stringify(base64)}); const bytes=new Uint8Array(raw.length);
    for(let i=0;i<raw.length;i++) bytes[i]=raw.charCodeAt(i);
    const transfer=new DataTransfer(); transfer.items.add(new File([bytes], 'sample.epub', {type:'application/epub+zip'}));
    input.files=transfer.files; input.dispatchEvent(new Event('change',{bubbles:true})); return true; })()`);
  await wait(`location.pathname.includes('/reader/') && [...document.querySelectorAll('.sentence')].some(e=>e.getBoundingClientRect().height>0 && e.textContent?.trim())`, 90_000);
  const importToFirstSentenceVisibleMs = performance.now() - started;
  const firstSentence = await evaluate(`[...document.querySelectorAll('.sentence')].find(e=>e.getBoundingClientRect().height>0 && e.textContent?.trim())?.textContent?.trim()`);
  await wait(`window.__benchTtsEvents?.some(e=>e.type==='ready')`, 180_000);
  const isolated = await evaluate(`(async () => {
    window.__benchWorkers.forEach(worker=>worker.terminate());
    const worker=window.__benchMakeWorker();
    try {
      const exchange=(message,terminal)=>new Promise((resolve,reject)=>{
        const timeout=setTimeout(()=>{cleanup();reject(new Error('worker timeout'));},180000); const started=performance.now();
        const onMessage=({data})=>{if(data?.type==='error'){cleanup();reject(new Error(data.message));}
          else if(terminal(data)){cleanup();resolve({ms:performance.now()-started, inputText:message.text ?? null,
            samples:data.wav?.length ?? null,sampleRate:data.sampleRate ?? null,duration:data.duration ?? null,backend:data.backend ?? null});}};
        const onError=e=>{cleanup();reject(new Error(e.message));};
        function cleanup(){clearTimeout(timeout);worker.removeEventListener('message',onMessage);worker.removeEventListener('error',onError);}
        worker.addEventListener('message',onMessage);worker.addEventListener('error',onError);worker.postMessage(message);
      });
      const load=await exchange(window.__benchWorkerInit,d=>d?.type==='ready'); const synthesis=[];
      for(let i=0;i<3;i++){const id='bench-'+i;synthesis.push(await exchange({type:'synthesize',id,text:'The lighthouse shines brightly.',speed:1,totalSteps:2},d=>d?.type==='complete' && d.id===id));}
      return {load,synthesis};
    } finally {worker.terminate();}
  })()`);
  console.log(JSON.stringify({schema:1, kind:'android-webview-probe', timestamp:new Date().toISOString(),
    fixture:{path:fixture, bytes:input.length, sha256:createHash('sha256').update(input).digest('hex')},
    navigationToFileInputReadyMs, importToFirstSentenceVisibleMs, firstSentence, isolated,
    limitations:['Single existing WebView context, not incognito or Chrome; caches may be warm.',
      'Controller-to-WebView file transfer is included. PCM delivery is not audible output.',
      'Android emulator with ARM translation is not physical-device performance.']}, null, 2));
} finally { ws.close(); }
