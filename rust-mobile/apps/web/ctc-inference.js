// Experimental inference client. Inputs must already be normalized mono
// 16 kHz PCM; results are raw logits, not word timings or UI highlights.
const MAX_SAMPLES = 16_000 * 20;

export class CtcInference {
  constructor({ workerFactory = () => new Worker(new URL('./ctc-inference.worker.js', import.meta.url), { type: 'module' }) } = {}) {
    this.workerFactory = workerFactory;
    this.nextId = 0;
    this.pending = new Map();
    this.busy = false;
  }

  request(type, extra = {}, transfer = []) {
    if (!this.worker) {
      const worker = this.workerFactory();
      this.worker = worker;
      worker.onmessage = ({ data }) => {
        if (this.worker !== worker) return;
        const pending = this.pending.get(data?.id);
        if (!pending) return;
        this.pending.delete(data.id);
        if (data.error) pending.reject(new Error(data.error));
        else pending.resolve(data);
      };
      worker.onerror = () => { if (this.worker === worker) this.reset(new Error('CTC worker failed')); };
    }
    const id = ++this.nextId;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      try { this.worker.postMessage({ id, type, ...extra }, transfer); }
      catch (error) { this.pending.delete(id); reject(error); }
    });
  }

  reset(reason = new DOMException('CTC inference cancelled', 'AbortError')) {
    this.worker?.terminate();
    this.worker = undefined;
    this.ready = false;
    this.initializing = undefined;
    for (const pending of this.pending.values()) pending.reject(reason);
    this.pending.clear();
  }

  /** Load the shared worker/session. Concurrent callers join one load; an
   * abort terminates that shared load and rejects all waiters. */
  async prepare({ signal } = {}) {
    if (signal?.aborted) throw new DOMException('CTC inference cancelled', 'AbortError');
    if (this.ready) return;
    const abort = () => this.reset();
    signal?.addEventListener('abort', abort, { once: true });
    try {
      if (signal?.aborted) throw new DOMException('CTC inference cancelled', 'AbortError');
      if (!this.initializing) {
        let operation;
        operation = this.request('init').then(() => {
          if (this.initializing !== operation) throw new DOMException('CTC inference cancelled', 'AbortError');
          this.ready = true;
        }).finally(() => {
          if (this.initializing === operation) this.initializing = undefined;
        });
        this.initializing = operation;
      }
      await this.initializing;
      if (signal?.aborted) throw new DOMException('CTC inference cancelled', 'AbortError');
    } finally { signal?.removeEventListener('abort', abort); }
  }

  async infer(samples, { signal } = {}) {
    if (this.busy) throw new Error('CTC inference is already running');
    if (!(samples instanceof Float32Array) || samples.length < 400 || samples.length > MAX_SAMPLES ||
        samples.some(value => !Number.isFinite(value))) throw new Error('invalid normalized 16 kHz PCM');
    if (signal?.aborted) throw new DOMException('CTC inference cancelled', 'AbortError');
    this.busy = true;
    const abort = () => this.reset();
    signal?.addEventListener('abort', abort, { once: true });
    try {
      await this.prepare();
      if (signal?.aborted) throw new DOMException('CTC inference cancelled', 'AbortError');
      // Preserve caller ownership of samples and bound the transferred copy.
      const copy = samples.slice();
      const result = await this.request('infer', { samples: copy }, [copy.buffer]);
      if (signal?.aborted) throw new DOMException('CTC inference cancelled', 'AbortError');
      return { frames: result.frames, vocab: result.vocab, scores: result.scores };
    } finally {
      signal?.removeEventListener('abort', abort);
      this.busy = false;
    }
  }

  close() { this.reset(); }
}
