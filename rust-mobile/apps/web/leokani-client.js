import { defaultGenerationSpeed, GENERATION_SPEED_PRESETS } from './generation-speed.js';

// One worker per playback session. Termination interrupts even an in-progress
// synchronous WASM inference and ensures old results cannot reach a new session.
export class LeokaniClient {
  constructor({ onProgress, workerUrl = './leokani.worker.js', voiceName = 'Leokani',
    legacySpeedPercent = defaultGenerationSpeed('leokani'), speedPercent = legacySpeedPercent } = {}) {
    if (!GENERATION_SPEED_PRESETS.includes(speedPercent)) throw new Error(`Invalid ${voiceName} generation speed`);
    this.sampleRate = 24000;
    this.worker = new Worker(workerUrl, { type: 'module' });
    this.pending = new Map();
    this.nextId = 0;
    this.closed = false;
    this.onProgress = onProgress;
    this.speedPercent = speedPercent;
    this.worker.onmessage = ({ data }) => {
      const pending = this.pending.get(data.id);
      if (!pending) return;
      if (data.progress) { try { this.onProgress?.(data.progress); } catch {} return; }
      // Workers from the previous shell generated at one fixed rate.
      if (!data.error && (data.speedPercent === undefined ? legacySpeedPercent : data.speedPercent) !== speedPercent) {
        this.fail(new Error(`${voiceName} worker version mismatch; reload the reader and try again.`));
        return;
      }
      this.pending.delete(data.id);
      if (data.error) pending.reject(new Error(data.error));
      else pending.resolve(data.done ? { done: true } : { pcm: data.pcm, timing: data.timing });
    };
    this.worker.onerror = event => this.fail(new Error(event.message || `${voiceName} worker failed`));
    this.worker.onmessageerror = () => this.fail(new Error(`${voiceName} worker response could not be read`));
  }
  fail(error) {
    if (this.closed) return;
    this.closed = true;
    this.worker.terminate();
    for (const pending of this.pending.values()) pending.reject(error);
    this.pending.clear();
  }
  close() { this.fail(new DOMException('Playback cancelled', 'AbortError')); }
  async request(text, signal, aligned = false) {
    if (signal.aborted || this.closed) throw new DOMException('Playback cancelled', 'AbortError');
    const id = ++this.nextId;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      try { this.worker.postMessage({ id, text, aligned, speedPercent: this.speedPercent, progress: true }); }
      catch (error) { this.pending.delete(id); reject(error); }
    });
  }
  synthesizeAligned(text, { signal }) { return this.request(text, signal, true); }
  chunks(text, signal, aligned) {
    let cancelled = false;
    const client = this;
    return {
      cancel() { cancelled = true; client.close(); },
      async *[Symbol.asyncIterator]() {
        if (cancelled || signal.aborted || client.closed) return;
        const id = ++client.nextId;
        let message = { id, text, aligned, speedPercent: client.speedPercent, stream: true, progress: true };
        while (!cancelled && !signal.aborted && !client.closed) {
          const part = await new Promise((resolve, reject) => {
            client.pending.set(id, { resolve, reject });
            try { client.worker.postMessage(message); }
            catch (error) { client.pending.delete(id); reject(error); }
          });
          if (cancelled || signal.aborted || client.closed || part.done) return;
          yield part;
          // Ask for the next chunk only after the consumer has accepted this
          // one; this bounds queued PCM and lets Stop terminate inference.
          message = { id, next: true };
        }
      },
    };
  }
  streamAligned(text, { signal }) { return this.chunks(text, signal, true); }
  stream(text, { signal }) {
    const stream = this.chunks(text, signal, false);
    return { cancel: () => stream.cancel(), async *[Symbol.asyncIterator]() { for await (const part of stream) yield part.pcm; } };
  }
}
