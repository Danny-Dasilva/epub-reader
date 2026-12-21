/*
 * Run on the existing Narrator app's own origin. This reads only local data
 * and downloads a JSON backup; it does not delete or change the library.
 * Original EPUB archives are not present in the current IndexedDB schema.
 */
(async () => {
  const request = indexedDB.open('narrator-db');
  const db = await new Promise((resolve, reject) => {
    request.onupgradeneeded = () => {
      request.transaction.abort();
      reject(new Error('Narrator library does not exist at this origin'));
    };
    request.onerror = () => reject(request.error);
    request.onsuccess = () => resolve(request.result);
  });

  const getAll = store => new Promise((resolve, reject) => {
    const result = db.transaction(store, 'readonly').objectStore(store).getAll();
    result.onsuccess = () => resolve(result.result);
    result.onerror = () => reject(result.error);
  });
  const unpack = async bytes => {
    const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
    return JSON.parse(await new Response(stream).text());
  };
  const dataUrl = blob => new Promise((resolve, reject) => {
    if (!blob) return resolve(null);
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
  try {
    const records = await getAll('books');
    const books = await Promise.all(records.map(async record => ({
      id: record.id,
      title: record.metadata.title,
      author: record.metadata.author,
      addedAt: record.addedAt,
      lastReadAt: record.lastReadAt,
      cover: await dataUrl(record.cover),
      chapters: await unpack(record.chaptersCompressed),
      toc: await unpack(record.tocCompressed),
    })));
    const saved = key => {
      const data = localStorage.getItem(key);
      if (!data) return null;
      try { return JSON.parse(data); } catch { return data; }
    };
    const progress = saved('epub-reader-progress')?.state?.progress ?? {};
    const preferences = Object.fromEntries(
      ['epub-reader-ui', 'epub-reader-playback', 'epub-reader-tts', 'epub-reader-sleep-timer']
        .map(key => [key, saved(key)]),
    );
    const payload = { format: 'narrator-web-library', version: 1,
      exportedAt: Date.now(), books, progress, preferences };
    const url = URL.createObjectURL(new Blob([JSON.stringify(payload)], { type: 'application/json' }));
    const link = document.createElement('a');
    link.href = url;
    link.download = 'narrator-library-backup.json';
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    return `Exported ${books.length} books. Keep the backup private; it contains your library.`;
  } finally {
    db.close();
  }
})().catch(error => console.error('Narrator export failed:', error));
