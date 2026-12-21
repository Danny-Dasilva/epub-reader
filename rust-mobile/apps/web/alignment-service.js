// Keep preprocessing, CTC decoding and model inference off the UI thread.
// A sentence is copied before transfer so its PCM remains available to play.
export class WordAlignmentClient {
  constructor({ voice, workerFactory = () => new Worker(new URL('./alignment-service.worker.js', import.meta.url), { type: 'module' }) } = {}) {
    this.voice = voice;
    this.workerFactory = workerFactory;
    this.pending = null;
    this.nextId = 0;
  }

  align(text, pcm, { signal } = {}) {
    if (this.pending) return Promise.reject(new Error('Word alignment is already running'));
    if (signal?.aborted) return Promise.reject(new DOMException('Alignment cancelled', 'AbortError'));
    if (typeof text !== 'string' || !(pcm instanceof Float32Array) || pcm.length < 600 || pcm.length > 24_000 * 20) {
      return Promise.reject(new Error('Invalid sentence audio for alignment'));
    }
    const copy = pcm.slice();
    const fields = { text, pcm: copy };
    if (this.voice === 'paradee') fields.voice = this.voice;
    return this.request('align', fields, [copy.buffer], signal);
  }

  prepare({ signal } = {}) {
    return this.request('prepare', {}, [], signal).then(() => undefined);
  }

  request(type, fields, transfer, signal) {
    if (this.pending) return Promise.reject(new Error('Word alignment is already running'));
    if (signal?.aborted) return Promise.reject(new DOMException('Alignment cancelled', 'AbortError'));
    let worker;
    try {
      if (!this.worker) {
        worker = this.workerFactory();
        this.worker = worker;
        worker.onmessage = ({ data }) => {
          if (this.worker !== worker || !this.pending || this.pending.id !== data?.id) return;
          const pending = this.pending;
          this.pending = null;
          pending.cleanup();
          if (data.error) pending.reject(new Error(data.error));
          else pending.resolve(data.words);
        };
        worker.onerror = () => { if (this.worker === worker) this.close(new Error('Word alignment worker failed')); };
      }
      worker = this.worker;
      const id = ++this.nextId;
      return new Promise((resolve, reject) => {
        const onAbort = () => this.close(new DOMException('Alignment cancelled', 'AbortError'));
        const cleanup = () => signal?.removeEventListener('abort', onAbort);
        this.pending = { id, resolve, reject, cleanup };
        signal?.addEventListener('abort', onAbort, { once: true });
        if (signal?.aborted) { onAbort(); return; }
        try { worker.postMessage({ id, type, ...fields }, transfer); }
        catch (error) { this.pending = null; cleanup(); reject(error); }
      });
    } catch (error) { return Promise.reject(error); }
  }

  close(reason = new DOMException('Alignment cancelled', 'AbortError')) {
    this.worker?.terminate();
    this.worker = undefined;
    if (this.pending) {
      const pending = this.pending;
      this.pending = null;
      pending.cleanup();
      pending.reject(reason);
    }
  }
}
