const opened = new Promise((resolve, reject) => {
  const request = indexedDB.open('narrator-rust-web', 3);
  let blocked = false;
  request.onblocked = () => {
    blocked = true;
    reject(new Error('Close older Narrator tabs and reload to update the library.'));
  };
  request.onupgradeneeded = ({ oldVersion }) => {
    if (oldVersion === 0) {
      request.result.createObjectStore('books', { keyPath: 'id' });
      request.result.createObjectStore('files');
    }
    if (oldVersion < 2) request.result.createObjectStore('covers');
    if (oldVersion < 3) {
      const speech = request.result.createObjectStore('prepared-speech', { keyPath: ['bookId', 'key'] });
      speech.createIndex('oldest', ['order', 'bytes']);
      speech.createIndex('book', ['bookId', 'bytes']);
      request.result.createObjectStore('prepared-speech-usage');
    }
  };
  request.onsuccess = () => {
    if (blocked) { request.result.close(); return; }
    request.result.onversionchange = () => request.result.close();
    resolve(request.result);
  };
  request.onerror = () => reject(request.error);
});

const req = request => new Promise((resolve, reject) => {
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});
const complete = tx => new Promise((resolve, reject) => {
  tx.oncomplete = resolve;
  tx.onabort = tx.onerror = () => reject(tx.error ?? new Error('Storage transaction failed'));
});

// Advance the version for incompatible model or timing changes.
const SPEECH_KEY_PREFIX = 'pcm-v1\0';
const storedSpeechKey = key => `${SPEECH_KEY_PREFIX}${key}`;
const MAX_SPEECH_BYTES = 32 * 1024 * 1024;
const MAX_SENTENCE_BYTES = 2 * 1024 * 1024;
const MAX_SPEECH_ENTRIES = 256;
const speechRange = bookId => IDBKeyRange.bound([bookId, 0], [bookId, MAX_SENTENCE_BYTES]);
const speechChanges = new EventTarget();
const speechChannelName = 'narrator-prepared-speech-evictions';
let speechChannel;

export function onPreparedSpeechEvicted(listener) {
  speechChanges.addEventListener('evicted', listener);
  if (!speechChannel && typeof BroadcastChannel === 'function') {
    try {
      speechChannel = new BroadcastChannel(speechChannelName);
      speechChannel.onmessage = () => speechChanges.dispatchEvent(new Event('evicted'));
    } catch {
      // Same-tab updates and visibility checks still refresh the inventory.
    }
  }
}

function reportPreparedSpeechEviction() {
  speechChanges.dispatchEvent(new Event('evicted'));
  if (typeof BroadcastChannel !== 'function') return;
  try {
    const channel = speechChannel ?? new BroadcastChannel(speechChannelName);
    try { channel.postMessage(null); } finally { if (!speechChannel) channel.close(); }
  } catch {
    // An unavailable cross-tab channel cannot undo a committed transaction.
  }
}

export async function listPreparedSpeechKeys(bookId) {
  const db = await opened;
  const index = db.transaction('prepared-speech', 'readonly').objectStore('prepared-speech').index('book');
  // Query only keys. Checking what is still saved must never copy the PCM.
  const records = await req(index.getAllKeys(speechRange(bookId)));
  return new Set(records.map(([, key]) => key).filter(key => key.startsWith(SPEECH_KEY_PREFIX))
    .map(key => key.slice(SPEECH_KEY_PREFIX.length)));
}

export async function readPreparedSpeechEntry(bookId, key) {
  const db = await opened;
  const entry = await req(db.transaction('prepared-speech').objectStore('prepared-speech')
    .get([bookId, storedSpeechKey(key)]));
  return entry ?? null;
}

export async function readPreparedSpeech(bookId, key) {
  return (await readPreparedSpeechEntry(bookId, key))?.chunks ?? null;
}

export async function savePreparedSpeech(bookId, key, { chunks, bytes, asr }, { evict = true } = {}) {
  if (!Number.isSafeInteger(bytes) || bytes <= 0 || bytes > MAX_SENTENCE_BYTES) return false;
  key = storedSpeechKey(key);
  const db = await opened;
  const tx = db.transaction(['books', 'prepared-speech', 'prepared-speech-usage'], 'readwrite');
  const done = complete(tx);
  try {
    const audio = tx.objectStore('prepared-speech');
    // A late result from another tab must not recreate audio for a removed book.
    if (!await req(tx.objectStore('books').getKey(bookId))) {
      await done;
      return false;
    }
    const primaryKey = [bookId, key];
    const stored = await req(audio.getKey(primaryKey));
    const previous = stored && asr ? await req(audio.get(primaryKey)) : null;
    if (stored && (!previous || previous.asr)) {
      await done;
      return false;
    }
    const usageStore = tx.objectStore('prepared-speech-usage');
    const usage = await req(usageStore.get('total')) ?? { bytes: 0, entries: 0, order: 0 };
    const growth = bytes - (previous?.bytes ?? 0);
    const full = () => usage.bytes + growth > MAX_SPEECH_BYTES || (!previous && usage.entries >= MAX_SPEECH_ENTRIES);
    // An alignment may replace bare PCM only with the exact samples it
    // describes. Optional timing must not evict other ready sentences.
    if ((previous || !evict) && full()) {
      await done;
      return false;
    }
    let evicted = false;
    while (full()) {
      const oldest = await req(audio.index('oldest').openKeyCursor());
      if (!oldest) throw new Error('Prepared audio inventory is inconsistent');
      audio.delete(oldest.primaryKey);
      evicted = true;
      usage.bytes -= oldest.key[1];
      usage.entries--;
    }
    const record = { bookId, key, chunks, bytes, asr, order: previous?.order ?? ++usage.order };
    if (previous) audio.put(record);
    else {
      audio.add(record);
      usage.entries++;
    }
    usage.bytes += growth;
    usageStore.put(usage, 'total');
    await done;
    if (evicted) reportPreparedSpeechEviction();
    return true;
  } catch (error) {
    try { tx.abort(); } catch {}
    await done.catch(() => {});
    throw error;
  }
}

export async function fingerprint(bytes) {
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  return Array.from(new Uint8Array(digest), x => x.toString(16).padStart(2, '0')).join('');
}
export async function listBooks() {
  const db = await opened;
  return (await req(db.transaction('books', 'readonly').objectStore('books').getAll()))
    .sort((a, b) => b.lastReadAt - a.lastReadAt);
}
export async function readBook(id) {
  const db = await opened;
  return req(db.transaction('files', 'readonly').objectStore('files').get(id));
}
export async function readBookEntry(id) {
  const db = await opened;
  return req(db.transaction('books', 'readonly').objectStore('books').get(id));
}
export async function readBookCover(id) {
  const db = await opened;
  return req(db.transaction('covers', 'readonly').objectStore('covers').get(id));
}

function storeCover(tx, id, cover) {
  const store = tx.objectStore('covers');
  if (cover) store.put(cover, id);
  else store.delete(id);
}

export async function removeBook(id) {
  const db = await opened;
  const tx = db.transaction(['books', 'files', 'covers', 'prepared-speech', 'prepared-speech-usage'], 'readwrite');
  const done = complete(tx);
  let evicted = false;
  try {
    tx.objectStore('books').delete(id);
    tx.objectStore('files').delete(id);
    tx.objectStore('covers').delete(id);
    const audio = tx.objectStore('prepared-speech');
    const range = speechRange(id);
    const usageStore = tx.objectStore('prepared-speech-usage');
    const usage = await req(usageStore.get('total'));
    if (usage) {
      const previousCount = usage.entries;
      const book = audio.index('book');
      for (let cursor = await req(book.openKeyCursor(range)); cursor; cursor = await req(book.openKeyCursor(range))) {
        audio.delete(cursor.primaryKey);
        usage.bytes -= cursor.key[1];
        usage.entries--;
      }
      evicted = usage.entries !== previousCount;
      if (evicted) usageStore.put(usage, 'total');
    }
  } catch (error) {
    // A synchronous failure after the first request must not commit only
    // one store. Observe the abort promise before returning the error.
    try { tx.abort(); } catch {}
    await done.catch(() => {});
    throw error;
  }
  await done;
  if (evicted) reportPreparedSpeechEviction();
}
export async function saveBook(id, bytes, book, expected, restored) {
  const db = await opened;
  const tx = db.transaction(['books', 'files', 'covers'], 'readwrite');
  const done = complete(tx);
  try {
    const store = tx.objectStore('books');
    const existing = await req(store.get(id));
    if (bytes === null && !existing) {
      await done;
      return false;
    }
    // Keep a position that another tab saved while the worker was parsing.
    const position = restored && (!existing || samePosition(existing, expected))
      ? { ...restored, positionVersion: 1 }
      : existing ?? { chapter: Math.max(0, book.chapters.findIndex(ch => ch.linear !== false)), sentence: 0, positionVersion: 1 };
    let hasCover = existing?.hasCover;
    if (hasCover === undefined) {
      const cover = previewCover(book);
      hasCover = !!cover;
      storeCover(tx, id, cover);
    }
    const entry = { ...position, id, title: book.title, author: book.author, hasCover, lastReadAt: Date.now() };
    store.put(entry);
    if (bytes !== null) tx.objectStore('files').put(bytes, id);
    await done;
    return entry;
  } catch (error) {
    // If a synchronous second write fails, do not commit the first write.
    // Also observe the transaction rejection when a request aborts it.
    try { tx.abort(); } catch {}
    await done.catch(() => {});
    throw error;
  }
}

export function previewCover(book) {
  // A card can fall back to its title when the cover alone exceeds 5 MiB.
  return typeof book.cover === 'string' && book.cover.length <= 7_000_000 &&
    /^data:image\/[\w.+-]+;base64,/i.test(book.cover) ? book.cover : null;
}

function samePosition(current, expected) {
  return expected && current.chapter === expected.chapter && current.sentence === expected.sentence &&
    current.positionVersion === expected.positionVersion && current.finished === expected.finished &&
    current.completedChapterMs === expected.completedChapterMs &&
    current.lastReadAt === expected.lastReadAt;
}

export async function backfillBookPreview(book, progress, cover) {
  const db = await opened;
  const tx = db.transaction(['books', 'covers'], 'readwrite');
  const done = complete(tx);
  try {
    const store = tx.objectStore('books');
    const current = await req(store.get(book.id));
    if (current && current.hasCover === undefined && samePosition(current, book)) {
      storeCover(tx, book.id, cover);
      const updated = { ...current, progress, hasCover: !!cover };
      store.put(updated);
      await done;
      return updated;
    }
    await done;
  } catch (error) {
    try { tx.abort(); } catch {}
    await done.catch(() => {});
    throw error;
  }
}

export async function savePosition(id, chapter, sentence, progress = null, finished = false, chapterTitle, completedChapterMs) {
  if (!id) return;
  const db = await opened;
  const tx = db.transaction('books', 'readwrite');
  const done = complete(tx);
  const store = tx.objectStore('books');
  const book = await req(store.get(id));
  if (book) {
    const updated = { ...book, chapter, sentence, progress, finished, chapterTitle, positionVersion: 1, lastReadAt: Date.now() };
    if (finished && Number.isSafeInteger(completedChapterMs) && completedChapterMs > 0) {
      updated.completedChapterMs = completedChapterMs;
    } else {
      delete updated.completedChapterMs;
    }
    store.put(updated);
  }
  await done;
}
