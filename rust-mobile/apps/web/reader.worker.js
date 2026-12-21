import init, { WebBook } from './pkg/reader_web.js';
import { bookPercent, bookSentenceLayout } from './speech-segments.js';

let book;
let staged;
let searchCache;
let initPromise;
self.onmessage = async ({ data }) => {
  try {
    if (data.type === 'close') {
      // Enqueue after an open that is already waiting for WASM initialization.
      if (initPromise) await initPromise;
      book?.free();
      staged?.book.free();
      book = undefined;
      staged = undefined;
      searchCache = undefined;
      return;
    }
    initPromise ??= init();
    await initPromise;
    if (data.type === 'open') {
      staged?.book.free();
      staged = undefined;
      const next = new WebBook(new Uint8Array(data.bytes));
      try {
        const document = JSON.parse(next.document_json());
        if (!document.chapters.length) throw new Error('No readable chapters found in this EPUB.');
        const position = data.savedPosition ?? data.legacyPosition;
        const migratedSentence = position
          ? next.migrate_title_position(position.chapter, position.sentence, position.title)
          : undefined;
        self.postMessage({ type: 'opened', requestId: data.requestId, book: document,
          pagination: JSON.parse(next.pagination_json()), migratedSentence });
        staged = { book: next, requestId: data.requestId };
      } catch (error) {
        next.free();
        throw error;
      }
    } else if (data.type === 'commit') {
      // Only a reader that accepted this document should switch the search index.
      if (staged?.requestId !== data.requestId) return;
      book?.free();
      book = staged.book;
      staged = undefined;
      searchCache = undefined;
    } else if (data.type === 'library-previews') {
      const { readBookEntry, readBook, previewCover, backfillBookPreview } = await import('./storage.js');
      for (const id of data.ids) {
        try {
          const saved = await readBookEntry(id);
          if (!saved || saved.hasCover !== undefined) continue;
          const bytes = await readBook(id);
          if (!bytes) continue;
          const candidate = new WebBook(new Uint8Array(bytes));
          try {
            const document = JSON.parse(candidate.document_json());
            const migrate = !saved.positionVersion || typeof saved.chapterTitle === 'string';
            const sentence = migrate ? candidate.migrate_title_position(saved.chapter, saved.sentence ?? 0,
              saved.positionVersion ? saved.chapterTitle : undefined) : saved.sentence;
            const progress = bookPercent(bookSentenceLayout(document), saved.chapter, sentence ?? 0, !!saved.finished);
            const updated = await backfillBookPreview(saved, progress, previewCover(document));
            if (updated) self.postMessage({ type: 'library-preview', entry: updated });
          } finally { candidate.free(); }
        } catch {
          // A missing or malformed legacy book leaves its existing card usable.
        }
      }
      self.postMessage({ type: 'library-previews-done' });
    } else if (data.type === 'search' && book) {
      const offset = Number.isSafeInteger(data.offset) && data.offset > 0 ? data.offset : 0;
      let results, total, actualOffset = 0;
      if (offset > 0 && searchCache?.query === data.query && offset < searchCache.total) {
        total = searchCache.total;
        actualOffset = offset;
        results = JSON.parse(book.search_page_json(data.query, offset, 50));
      } else {
        ({ results, total } = JSON.parse(book.search_with_total_json(data.query, 50)));
        searchCache = { query: data.query, total };
        if (offset > 0 && offset < total) {
          actualOffset = offset;
          results = JSON.parse(book.search_page_json(data.query, offset, 50));
        }
      }
      self.postMessage({ type: 'results', requestId: data.requestId, query: data.query, offset: actualOffset, results, total });
    }
  } catch (error) {
    self.postMessage({ type: 'error', requestId: data.requestId, query: data.type === 'search' ? data.query : undefined,
      offset: data.type === 'search' ? (data.offset ?? 0) : undefined, message: error?.message ?? String(error) });
  }
};
