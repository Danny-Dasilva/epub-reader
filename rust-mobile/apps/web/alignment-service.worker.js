import { WordAligner } from './word-aligner.js';

let alignerPromise;
let busy = false;

self.onmessage = async ({ data }) => {
  const { id, text, pcm, voice, type = 'align' } = data ?? {};
  if (!Number.isSafeInteger(id) || id < 1) return;
  if (!['prepare', 'align'].includes(type)) return;
  if (busy) { self.postMessage({ id, error: 'Word alignment worker is busy' }); return; }
  busy = true;
  try {
    alignerPromise ??= import('./pkg/reader_web.js').then(async core => {
      await core.default();
      return new WordAligner({ core });
    }).catch(error => { alignerPromise = null; throw error; });
    const aligner = await alignerPromise;
    if (type === 'prepare') {
      await aligner.prepare();
      self.postMessage({ id, ready: true });
    } else {
      const words = await aligner.align(text, pcm, { voice });
      self.postMessage({ id, words });
    }
  } catch (error) {
    self.postMessage({ id, error: String(error?.message ?? error) });
  } finally { busy = false; }
};
