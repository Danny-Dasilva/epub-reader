//! Persistent local library. Keep one instance per app data directory.
//!
//! Books are stored as original EPUB bytes, with a content hash as the key.
//! Metadata is atomically replaced only after the book is durable, so an
//! interrupted import can leave an orphan file, but not an entry to no book.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

mod backup;
mod recovery;
pub mod web_appearance;

pub use backup::{BackupReport, RestoreReport, is_backup};
pub use reader_epub::problem::{Problem, explain};
pub use recovery::Recovery;

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub chapter_id: String,
    pub sentence_index: usize,
    /// Context can recover a location when tokenization changes.
    pub sentence_text: String,
    pub updated_at_ms: u64,
    /// The saved sentence reached its end; older positions default to its start.
    #[serde(default)]
    pub sentence_finished: bool,
    /// Observed playback duration at the confirmed end of the chapter.
    #[cfg(feature = "completed-chapter-clock")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_chapter_ms: Option<u64>,
}

impl Progress {
    /// Do not transfer completion to different text after an EPUB reparse.
    pub fn finished_at(&self, chapter: &reader_epub::Chapter, sentence: usize) -> bool {
        self.sentence_finished && self.chapter_id == chapter.id && self.sentence_index == sentence
            && chapter.sentences.get(sentence).is_some_and(|s| s.text == self.sentence_text)
    }

    #[cfg(feature = "completed-chapter-clock")]
    pub fn chapter_completion_ms(&self, chapter: &reader_epub::Chapter, sentence: usize) -> Option<u64> {
        if sentence.checked_add(1) != Some(chapter.sentences.len()) || !self.finished_at(chapter, sentence) {
            return None;
        }
        self.completed_chapter_ms.filter(|&ms| ms > 0)
    }
}

/// Small display-only summary bound to one saved position. It can be dropped
/// and recomputed without affecting reading progress or EPUB data.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProgressPreview {
    pub chapter_id: String,
    pub sentence_index: usize,
    pub updated_at_ms: u64,
    pub chapter_title: String,
    pub book_percent: Option<u32>,
    #[serde(default)]
    pub sentence_finished: bool,
    /// Display-only accounting version; legacy previews are lazily rebuilt.
    #[serde(default)]
    pub accounting_version: u8,
}

impl ProgressPreview {
    const ACCOUNTING_VERSION: u8 = 3;
    pub fn for_position(book: &reader_epub::Book, chapter_index: usize, progress: &Progress) -> Option<Self> {
        Self::for_indexed_position(book, &reader_epub::speech_cursor::SpeechIndex::new(book), chapter_index, progress)
    }

    /// Reuse the speech counts already computed for this book.
    pub fn for_indexed_position(book: &reader_epub::Book, index: &reader_epub::speech_cursor::SpeechIndex,
        chapter_index: usize, progress: &Progress) -> Option<Self> {
        let chapter = book.chapters.get(chapter_index)?;
        let image_only_start = chapter.sentences.is_empty() && progress.sentence_index == 0 && progress.sentence_text.is_empty();
        if chapter.id != progress.chapter_id || (!image_only_start && progress.sentence_index >= chapter.sentences.len()) {
            return None;
        }
        let chapter_before = progress.sentence_index.saturating_add(usize::from(
            progress.finished_at(chapter, progress.sentence_index)));
        let (before, total) = index.book_position(chapter_index, chapter_before)?;
        let (before, total) = (before as u128, total as u128);
        Some(Self { chapter_id: progress.chapter_id.clone(), sentence_index: progress.sentence_index,
            updated_at_ms: progress.updated_at_ms, sentence_finished: progress.sentence_finished,
            chapter_title: book.place_name(chapter_index, progress.sentence_index),
            // Rounded whole percentages must not claim completion while any
            // visible sentence remains, even in books with hundreds of rows.
            book_percent: (total > 0).then(|| {
                let rounded = ((before.saturating_mul(100) + total / 2) / total).min(100) as u32;
                if before < total { rounded.min(99) } else { rounded }
            }),
            accounting_version: Self::ACCOUNTING_VERSION })
    }
    pub fn matches(&self, progress: &Progress) -> bool {
        self.accounting_version == Self::ACCOUNTING_VERSION
            && self.chapter_id == progress.chapter_id && self.sentence_index == progress.sentence_index
            && self.updated_at_ms == progress.updated_at_ms && self.sentence_finished == progress.sentence_finished
    }

    /// Use the same recovered location and completion rule as the reader,
    /// while binding the display-only preview to the original saved progress.
    pub fn for_recovered_position(book: &reader_epub::Book, chapter_index: usize, progress: &Progress) -> Option<Self> {
        let chapter = book.chapters.get(chapter_index)?;
        if chapter.id != progress.chapter_id { return None; }
        let sentence = resolve_sentence_progress(chapter, progress);
        let mut position = progress.clone();
        position.sentence_index = sentence;
        position.sentence_finished = progress.finished_at(chapter, sentence);
        let mut preview = Self::for_position(book, chapter_index, &position)?;
        preview.sentence_index = progress.sentence_index;
        preview.sentence_finished = progress.sentence_finished;
        Some(preview)
    }
}

/// Resolve saved progress against a reparsed chapter, retaining the bounded
/// index when exact or boundary-fragment recovery is ambiguous.
pub fn resolve_sentence_progress(chapter: &reader_epub::Chapter, progress: &Progress) -> usize {
    // Prefix/suffix similarity inside a word is not evidence of a sentence
    // boundary (e.g. "Home" versus "Homework"). A recognized delimiter on
    // either side also permits scripts that do not use spaces between sentences.
    fn boundary(text: &str, offset: usize) -> bool {
        let separator = |c: char| {
            c.is_whitespace()
                || matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | ',' | ';' | ':' | '…')
        };
        text[..offset].chars().next_back().is_some_and(separator)
            || text[offset..].chars().next().is_some_and(separator)
    }
    fn credible_fragment(fragment: &str) -> bool {
        let len = fragment.chars().count();
        len >= 4
            && (len >= 12
                || fragment
                    .chars()
                    .any(|c| matches!(c, '.' | '!' | '?' | '。' | '！' | '？')))
    }
    let sentences = &chapter.sentences;
    if sentences.is_empty() {
        return 0;
    }
    let bounded = progress.sentence_index.min(sentences.len() - 1);
    if sentences
        .get(progress.sentence_index)
        .is_some_and(|sentence| sentence.text == progress.sentence_text)
    {
        return progress.sentence_index;
    }
    if progress.sentence_text.is_empty() {
        return bounded;
    }
    let mut matches = sentences
        .iter()
        .enumerate()
        .filter(|(_, sentence)| sentence.text == progress.sentence_text);
    match (matches.next(), matches.next()) {
        (Some((index, _)), None) => return index,
        (Some(_), Some(_)) => return bounded,
        _ => {}
    }
    // Earlier versions dropped note markers or stored them as ordinary digits,
    // and did not end a sentence at one. Its letters still identify it.
    let letters = |text: &str| text.chars().filter(|c| c.is_alphabetic()).collect::<String>();
    let saved_letters = letters(&progress.sentence_text);
    if saved_letters.chars().count() >= 12 {
        let keys: Vec<String> = sentences.iter().map(|sentence| letters(&sentence.text)).collect();
        let unique = |test: &dyn Fn(&str) -> bool| {
            let mut found = keys.iter().enumerate().filter(|(_, key)| test(key)).map(|(index, _)| index);
            found.next().filter(|_| found.next().is_none())
        };
        if let Some(index) = unique(&|key| key == saved_letters) { return index; }
        // A sentence that used to run on past its marker now starts there.
        let marked = |index: &usize| sentences[*index].spoken.is_some();
        if let Some(index) = unique(&|key| key.chars().count() >= 12 && saved_letters.starts_with(key)).filter(marked) { return index; }
    }
    // A parser update can merge a previously split sentence or split an old
    // one. Recover only a unique exact prefix/suffix relationship; repeated
    // or unrelated text remains ambiguous and retains the old bounded index.
    let mut partial = sentences.iter().enumerate().filter(|(_, sentence)| {
        let candidate = sentence.text.as_str();
        let saved = progress.sentence_text.as_str();
        (credible_fragment(saved)
            && candidate.strip_prefix(saved).is_some_and(|rest| {
                !rest.is_empty() && boundary(candidate, saved.len())
            }))
            || (credible_fragment(saved)
                && candidate.strip_suffix(saved).is_some_and(|rest| {
                    !rest.is_empty() && boundary(candidate, candidate.len() - saved.len())
                }))
            || (credible_fragment(candidate)
                && saved.strip_prefix(candidate).is_some_and(|rest| {
                    !rest.is_empty() && boundary(saved, candidate.len())
                }))
    });
    match (partial.next(), partial.next()) {
        (Some((index, _)), None) => index,
        _ => bounded,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BookEntry {
    pub id: String,
    pub title: String,
    pub author: String,
    pub added_at_ms: u64,
    pub progress: Option<Progress>,
    #[serde(default)]
    pub format: BookFormat,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BookFormat {
    #[default]
    Epub,
    ParsedJson,
}

impl BookFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::ParsedJson => "json",
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Index {
    version: u32,
    books: Vec<BookEntry>,
    #[serde(default)]
    web_preferences: Option<serde_json::Value>,
    #[serde(default)]
    progress_previews: std::collections::HashMap<String, ProgressPreview>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ImportReport {
    pub added: usize,
    pub already_present: usize,
}

pub struct Library {
    root: PathBuf,
    index: Mutex<Index>,
    recovery: Option<Recovery>,
    /// Held while a backup is imported, because its unfinished files share a directory.
    restoring: Mutex<()>,
}

/// A disposable, bounded JPEG cache; EPUB bytes remain the source of truth.
const MAX_COVER_THUMBNAIL_BYTES: usize = 128 * 1024;

impl Library {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let root = path.as_ref().to_path_buf();
        fs::create_dir_all(root.join("books")).map_err(|e| e.to_string())?;
        let (index, recovery) = recovery::load(&root)?;
        Ok(Self {
            root,
            index: Mutex::new(index),
            recovery,
            restoring: Mutex::new(()),
        })
    }

    /// How a missing or damaged index was recovered when the library opened.
    /// Tell the user once; the next start opens the repaired index normally.
    pub fn recovery(&self) -> Option<&Recovery> { self.recovery.as_ref() }

    pub fn books(&self) -> Result<Vec<BookEntry>, String> {
        Ok(self
            .index
            .lock()
            .map_err(|_| "library lock poisoned")?
            .books
            .clone())
    }

    pub fn progress_previews(&self) -> Result<std::collections::HashMap<String, ProgressPreview>, String> {
        Ok(self.index.lock().map_err(|_| "library lock poisoned")?.progress_previews.clone())
    }

    /// Fill a missing display preview only if the saved position still equals
    /// the one used to calculate it. This must not overwrite newer progress or
    /// a preview written by another task while a book was being parsed.
    pub fn backfill_progress_preview(&self, id: &str, progress: &Progress, preview: ProgressPreview) -> Result<bool, String> {
        if !preview.matches(progress) { return Err("progress preview does not match position".into()); }
        let mut index = self.index.lock().map_err(|_| "library lock poisoned")?;
        let current = index.books.iter().find(|entry| entry.id == id).and_then(|entry| entry.progress.as_ref());
        if current != Some(progress) { return Ok(false); }
        if index.progress_previews.get(id).is_some_and(|existing| existing.matches(progress)) { return Ok(false); }
        let previous = index.progress_previews.insert(id.to_owned(), preview);
        if let Err(error) = self.save(&index) {
            match previous {
                Some(value) => { index.progress_previews.insert(id.to_owned(), value); }
                None => { index.progress_previews.remove(id); }
            }
            return Err(error);
        }
        Ok(true)
    }

    /// Compute a display preview for an old entry using strict background
    /// size limits. Parsing happens outside the index lock; a concurrent
    /// position change or removal prevents the result being installed.
    pub fn backfill_preview_bounded(&self, entry: &BookEntry, byte_limit: u64, expanded_limit: u64) -> Result<Option<ProgressPreview>, String> {
        self.backfill_preview_bounded_and_cancel(entry, byte_limit, expanded_limit, &|| false)
    }

    /// As above, but abandon optional work when the caller leaves the library.
    pub fn backfill_preview_bounded_and_cancel(&self, entry: &BookEntry, byte_limit: u64, expanded_limit: u64, cancelled: &dyn Fn() -> bool) -> Result<Option<ProgressPreview>, String> {
        if cancelled() { return Ok(None); }
        let Some(progress) = entry.progress.as_ref() else { return Ok(None); };
        {
            let index = self.index.lock().map_err(|_| "library lock poisoned")?;
            if !index.books.iter().any(|current| current.id == entry.id && current.progress.as_ref() == Some(progress) && current.format == entry.format) {
                return Ok(None);
            }
            if let Some(preview) = index.progress_previews.get(&entry.id).filter(|preview| preview.matches(progress)) {
                return Ok(Some(preview.clone()));
            }
        }
        let bytes = self.read_book_bounded(&entry.id, byte_limit)?;
        if cancelled() { return Ok(None); }
        let book: reader_epub::Book = match entry.format {
            BookFormat::Epub => reader_epub::parse_epub_with_expanded_limit_and_cancel(&bytes, expanded_limit, cancelled)?,
            BookFormat::ParsedJson => serde_json::from_slice(&bytes).map_err(|e| format!("invalid stored book: {e}"))?,
        };
        if cancelled() { return Ok(None); }
        let Some(chapter_index) = book.chapters.iter().position(|chapter| chapter.id == progress.chapter_id) else { return Ok(None); };
        let Some(preview) = ProgressPreview::for_recovered_position(&book, chapter_index, progress) else { return Ok(None); };
        if cancelled() { return Ok(None); }
        if self.backfill_progress_preview(&entry.id, progress, preview.clone())? { return Ok(Some(preview)); }
        let index = self.index.lock().map_err(|_| "library lock poisoned")?;
        Ok(index.books.iter().find(|current| current.id == entry.id && current.progress.as_ref() == Some(progress))
            .and_then(|_| index.progress_previews.get(&entry.id)).filter(|saved| saved.matches(progress)).cloned())
    }

    pub fn read_cover_thumbnail(&self, id: &str) -> Result<Option<Vec<u8>>, String> {
        if !valid_id(id) { return Err("invalid book id".into()); }
        let index = self.index.lock().map_err(|_| "library lock poisoned")?;
        if !index.books.iter().any(|entry| entry.id == id) { return Err("book not found".into()); }
        let file = match File::open(self.root.join("covers").join(format!("{id}.jpg"))) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.to_string()),
        };
        drop(index);
        let mut bytes = Vec::new();
        file.take((MAX_COVER_THUMBNAIL_BYTES + 1) as u64).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        if bytes.len() > MAX_COVER_THUMBNAIL_BYTES || !bytes.starts_with(&[0xff, 0xd8, 0xff]) { return Ok(None); }
        Ok(Some(bytes))
    }

    pub fn store_cover_thumbnail(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        if !valid_id(id) { return Err("invalid book id".into()); }
        if bytes.len() > MAX_COVER_THUMBNAIL_BYTES || !bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            return Err("invalid cover thumbnail".into());
        }
        let index = self.index.lock().map_err(|_| "library lock poisoned")?;
        if !index.books.iter().any(|entry| entry.id == id) { return Err("book not found".into()); }
        let directory = self.root.join("covers");
        fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        atomic_write(&directory.join(format!("{id}.jpg")), bytes).map_err(|error| error.to_string())
    }

    /// Import the JSON generated by tools/export-web-library.js. All book
    /// conversion and progress validation occurs before the index is changed.
    /// Duplicate imports preserve existing native progress.
    pub fn import_web_backup(&self, data: &[u8]) -> Result<ImportReport, String> {
        let backup: serde_json::Value =
            serde_json::from_slice(data).map_err(|e| format!("invalid backup: {e}"))?;
        if backup.get("format").and_then(|x| x.as_str()) != Some("narrator-web-library")
            || backup.get("version").and_then(|x| x.as_u64()) != Some(1)
        {
            return Err("unsupported backup format or version".into());
        }
        let books = backup
            .get("books")
            .and_then(|x| x.as_array())
            .ok_or("backup missing books")?;
        let mut prepared = Vec::with_capacity(books.len());
        for original in books {
            let text = serde_json::to_string(original).map_err(|e| e.to_string())?;
            let book = reader_epub::import_web_book_json(&text)?;
            let legacy_progress = backup.get("progress").and_then(|p| p.get(&book.id));
            let progress = if let Some(p) = legacy_progress {
                let chapter = p
                    .get("chapterIndex")
                    .and_then(|x| x.as_u64())
                    .and_then(|x| usize::try_from(x).ok())
                    .and_then(|i| book.chapters.get(i))
                    .ok_or("invalid backup chapter progress")?;
                let position = p
                    .get("sentenceIndex")
                    .and_then(|x| x.as_u64())
                    .and_then(|x| usize::try_from(x).ok())
                    .ok_or("invalid backup sentence progress")?;
                let sentence = chapter
                    .sentences
                    .get(position)
                    .ok_or("backup sentence progress outside chapter")?;
                Some(Progress {
                    #[cfg(feature = "completed-chapter-clock")]
                    completed_chapter_ms: None,
                    sentence_finished: false,
                    chapter_id: chapter.id.clone(),
                    sentence_index: position,
                    sentence_text: sentence.text.clone(),
                    updated_at_ms: p.get("lastReadAt").and_then(|x| x.as_u64()).unwrap_or(0),
                })
            } else {
                None
            };
            let added = original
                .get("addedAt")
                .and_then(|x| x.as_u64())
                .unwrap_or(0);
            let bytes = serde_json::to_vec(&book).map_err(|e| e.to_string())?;
            let id = format!("{:x}", Sha256::digest(&bytes));
            let preview = progress.as_ref().and_then(|position| {
                let chapter_index = book.chapters.iter().position(|chapter| chapter.id == position.chapter_id)?;
                ProgressPreview::for_recovered_position(&book, chapter_index, position)
            });
            prepared.push((
                BookEntry {
                    id,
                    title: book.title,
                    author: book.author,
                    added_at_ms: added,
                    progress,
                    format: BookFormat::ParsedJson,
                },
                bytes,
                preview,
            ));
        }
        let mut index = self.index.lock().map_err(|_| "library lock poisoned")?;
        let previous_length = index.books.len();
        let previous_preferences = index.web_preferences.clone();
        let mut added_previews = Vec::new();
        let mut report = ImportReport {
            added: 0,
            already_present: 0,
        };
        for (entry, bytes, preview) in prepared {
            if index.books.iter().any(|existing| existing.id == entry.id) {
                if let Err(e) = restore_missing_book(
                    &self.root.join("books").join(format!("{}.json", entry.id)),
                    &bytes,
                ) {
                    index.books.truncate(previous_length);
                    for id in &added_previews { index.progress_previews.remove(id); }
                    return Err(e.to_string());
                }
                report.already_present += 1;
                continue;
            }
            if let Err(e) = atomic_write(
                &self.root.join("books").join(format!("{}.json", entry.id)),
                &bytes,
            ) {
                index.books.truncate(previous_length);
                for id in &added_previews { index.progress_previews.remove(id); }
                return Err(e.to_string());
            }
            if let Some(preview) = preview {
                added_previews.push(entry.id.clone());
                index.progress_previews.insert(entry.id.clone(), preview);
            }
            index.books.push(entry);
            report.added += 1;
        }
        index.web_preferences = backup.get("preferences").cloned();
        if let Err(e) = self.save(&index) {
            index.books.truncate(previous_length);
            for id in &added_previews { index.progress_previews.remove(id); }
            index.web_preferences = previous_preferences;
            return Err(e);
        }
        Ok(report)
    }

    /// Raw legacy preferences are preserved even before native settings exist.
    pub fn web_preferences(&self) -> Result<Option<serde_json::Value>, String> {
        Ok(self
            .index
            .lock()
            .map_err(|_| "library lock poisoned")?
            .web_preferences
            .clone())
    }

    /// Parse before saving. Duplicate imports return the existing entry and
    /// preserve its progress; file contents, rather than book title, define ID.
    pub fn import(&self, epub: &[u8], added_at_ms: u64) -> Result<BookEntry, String> {
        self.import_with_book(epub, added_at_ms)
            .map(|(entry, _)| entry)
    }

    /// Import and return the parsed document so the caller does not parse a
    /// large EPUB a second time merely to display it.
    pub fn import_with_book(
        &self,
        epub: &[u8],
        added_at_ms: u64,
    ) -> Result<(BookEntry, reader_epub::Book), String> {
        let book = reader_epub::parse_epub(epub)?;
        if book.chapters.is_empty() {
            return Err(reader_epub::problem::NO_READABLE_TEXT.into());
        }
        let id = format!("{:x}", Sha256::digest(epub));
        let mut index = self.index.lock().map_err(|_| "library lock poisoned")?;
        if let Some(entry) = index.books.iter().find(|entry| entry.id == id) {
            restore_missing_book(&self.root.join("books").join(format!("{id}.epub")), epub)
                .map_err(|e| e.to_string())?;
            return Ok((entry.clone(), book));
        }
        let path = self.root.join("books").join(format!("{id}.epub"));
        atomic_write(&path, epub).map_err(|e| e.to_string())?;
        let entry = BookEntry {
            id,
            title: book.title.clone(),
            author: book.author.clone(),
            added_at_ms,
            progress: None,
            format: BookFormat::Epub,
        };
        index.books.push(entry.clone());
        if let Err(e) = self.save(&index) {
            index.books.pop();
            return Err(e);
        }
        Ok((entry, book))
    }

    /// Store a validated and converted legacy web document. Existing web
    /// installations did not retain the original EPUB archive.
    pub fn import_parsed(
        &self,
        book: &reader_epub::Book,
        added_at_ms: u64,
        progress: Option<Progress>,
    ) -> Result<BookEntry, String> {
        let bytes = serde_json::to_vec(book).map_err(|e| e.to_string())?;
        let id = format!("{:x}", Sha256::digest(&bytes));
        let mut index = self.index.lock().map_err(|_| "library lock poisoned")?;
        if let Some(entry) = index.books.iter().find(|entry| entry.id == id) {
            restore_missing_book(&self.root.join("books").join(format!("{id}.json")), &bytes)
                .map_err(|e| e.to_string())?;
            return Ok(entry.clone());
        }
        atomic_write(&self.root.join("books").join(format!("{id}.json")), &bytes)
            .map_err(|e| e.to_string())?;
        let entry = BookEntry {
            id,
            title: book.title.clone(),
            author: book.author.clone(),
            added_at_ms,
            progress,
            format: BookFormat::ParsedJson,
        };
        let preview = entry.progress.as_ref().and_then(|position| {
            let chapter_index = book.chapters.iter().position(|chapter| chapter.id == position.chapter_id)?;
            ProgressPreview::for_recovered_position(book, chapter_index, position)
        });
        if let Some(preview) = preview { index.progress_previews.insert(entry.id.clone(), preview); }
        index.books.push(entry.clone());
        if let Err(e) = self.save(&index) {
            index.books.pop();
            index.progress_previews.remove(&entry.id);
            return Err(e);
        }
        Ok(entry)
    }

    pub fn read_book(&self, id: &str) -> Result<Vec<u8>, String> {
        let mut file = self.open_book_file(id)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    }

    /// Read a book for optional background work without unbounded allocation.
    pub fn read_book_bounded(&self, id: &str, limit: u64) -> Result<Vec<u8>, String> {
        let file = self.open_book_file(id)?;
        if file.metadata().map_err(|e| e.to_string())?.len() > limit {
            return Err("book exceeds background read limit".into());
        }
        let mut bytes = Vec::new();
        file.take(limit.saturating_add(1)).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > limit { return Err("book exceeds background read limit".into()); }
        Ok(bytes)
    }

    /// Open a read-only book handle under the library index lock. The handle
    /// remains usable if the book is removed after this call.
    pub fn open_book_for_background_read(&self, id: &str) -> Result<File, String> {
        self.open_book_file(id)
    }

    /// Open under the index lock, so removal cannot invalidate the lookup
    /// before the handle is acquired. Reading can then proceed without
    /// blocking unrelated progress updates and library operations.
    fn open_book_file(&self, id: &str) -> Result<File, String> {
        if !valid_id(id) {
            return Err("invalid book id".into());
        }
        let index = self.index.lock().map_err(|_| "library lock poisoned")?;
        let entry = index
            .books
            .iter()
            .find(|entry| entry.id == id)
            .ok_or("book not found")?;
        File::open(
            self.root
                .join("books")
                .join(format!("{id}.{}", entry.format.extension())),
        )
        .map_err(|e| e.to_string())
    }

    pub fn set_progress(&self, id: &str, progress: Progress) -> Result<(), String> {
        self.set_progress_with_preview(id, progress, None)
    }

    /// Save progress and its optional display summary atomically. A stale
    /// summary is never allowed to describe a different saved position.
    pub fn set_progress_with_preview(&self, id: &str, progress: Progress, preview: Option<ProgressPreview>) -> Result<(), String> {
        if preview.as_ref().is_some_and(|value| !value.matches(&progress)) {
            return Err("progress preview does not match position".into());
        }
        let mut index = self.index.lock().map_err(|_| "library lock poisoned")?;
        let pos = index
            .books
            .iter()
            .position(|entry| entry.id == id)
            .ok_or("book not found")?;
        let previous = index.books[pos].progress.replace(progress);
        let old_preview = match preview {
            Some(value) => index.progress_previews.insert(id.to_owned(), value),
            None => index.progress_previews.remove(id),
        };
        if let Err(e) = self.save(&index) {
            index.books[pos].progress = previous;
            match old_preview {
                Some(value) => { index.progress_previews.insert(id.to_owned(), value); }
                None => { index.progress_previews.remove(id); }
            }
            return Err(e);
        }
        Ok(())
    }

    /// Remove the index entry before deleting bytes. A failed index update
    /// leaves the original book intact; a failed file deletion leaves an orphan.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        if !valid_id(id) {
            return Err("invalid book id".into());
        }
        let mut index = self.index.lock().map_err(|_| "library lock poisoned")?;
        let pos = index
            .books
            .iter()
            .position(|entry| entry.id == id)
            .ok_or("book not found")?;
        let entry = index.books.remove(pos);
        let preview = index.progress_previews.remove(id);
        if let Err(e) = self.save(&index) {
            index.books.insert(pos, entry);
            if let Some(preview) = preview { index.progress_previews.insert(id.to_owned(), preview); }
            return Err(e);
        }
        // A failed cache cleanup must not make a successful book removal fail.
        let _ = fs::remove_file(self.root.join("covers").join(format!("{id}.jpg")));
        let path = self
            .root
            .join("books")
            .join(format!("{id}.{}", entry.format.extension()));
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!(
                "book removed from library but stored file could not be deleted: {e}"
            )),
        }
    }

    fn save(&self, index: &Index) -> Result<(), String> {
        save_index(&self.root, index)
    }
}

fn save_index(root: &Path, index: &Index) -> Result<(), String> {
    let bytes = serde_json::to_vec(index).map_err(|e| e.to_string())?;
    atomic_write(&root.join(recovery::INDEX), &bytes).map_err(|e| e.to_string())?;
    // The copy comes from memory, never from the file on disk, so damage to
    // library.json cannot reach it. The change itself is already saved.
    let _ = atomic_write(&root.join(recovery::LAST_GOOD), &bytes);
    Ok(())
}

fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// Reimporting an indexed book can repair a missing file without changing its
/// saved progress. Leave existing files untouched, including damaged files.
fn restore_missing_book(path: &Path, data: &[u8]) -> io::Result<()> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidData, "book path is not a file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => atomic_write(path, data),
        Err(e) => Err(e),
    }
}

fn sync_directory(_path: &Path) {
    #[cfg(unix)]
    if let Ok(directory) = File::open(_path) {
        let _ = directory.sync_all();
    }
}

fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing parent"))?;
    let name = format!(
        ".narrator-{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    );
    let temp = parent.join(name);
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)?;
        file.write_all(data)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        // Once rename succeeds the new index is visible. A later directory
        // fsync failure must not be reported as an uncommitted write: callers
        // would roll back their in-memory state while disk has moved forward.
        sync_directory(parent);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const EPUB: &[u8] = include_bytes!("../../../../e2e/fixtures/sample.epub");

    #[test]
    fn rejects_an_epub_with_no_readable_chapters_before_writing_to_the_library() {
        let empty_epub = include_bytes!("../tests/fixtures/empty-spine.epub");
        assert!(reader_epub::parse_epub(empty_epub).unwrap().chapters.is_empty());
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let existing = library.import(EPUB, 0).unwrap();

        assert_eq!(library.import(empty_epub, 1).unwrap_err(), "No readable chapters found in this EPUB.");

        let reopened = Library::open(dir.path()).unwrap();
        let books = reopened.books().unwrap();
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].id, existing.id);
        assert_eq!(fs::read_dir(dir.path().join("books")).unwrap().count(), 1);
    }

    #[test]
    fn bounded_background_read_never_returns_an_oversized_book() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let entry = library.import(EPUB, 0).unwrap();
        assert_eq!(library.read_book_bounded(&entry.id, EPUB.len() as u64).unwrap(), EPUB);
        let mut streamed = Vec::new();
        library.open_book_for_background_read(&entry.id).unwrap().read_to_end(&mut streamed).unwrap();
        assert_eq!(streamed, EPUB);
        assert!(library.read_book_bounded(&entry.id, (EPUB.len() - 1) as u64).is_err());
        assert!(library.read_book_bounded("../invalid", u64::MAX).is_err());
    }

    #[test]
    fn preview_is_bound_to_progress_and_survives_restart() {
        let legacy: Index = serde_json::from_str(r#"{"version":1,"books":[]}"#).unwrap();
        assert!(legacy.progress_previews.is_empty());
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let entry = library.import(EPUB, 0).unwrap();
        let book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter_index = book.chapters.iter().position(|c| !c.sentences.is_empty()).unwrap();
        let chapter = &book.chapters[chapter_index];
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false, chapter_id: chapter.id.clone(), sentence_index: 0,
            sentence_text: chapter.sentences[0].text.clone(), updated_at_ms: 55 };
        let preview = ProgressPreview::for_position(&book, chapter_index, &progress).unwrap();
        assert!(preview.matches(&progress));
        assert!(preview.book_percent.unwrap() <= 100);
        library.set_progress_with_preview(&entry.id, progress.clone(), Some(preview.clone())).unwrap();
        let mut stale = preview.clone(); stale.updated_at_ms += 1;
        assert!(library.set_progress_with_preview(&entry.id, progress.clone(), Some(stale)).is_err());
        drop(library);
        let library = Library::open(dir.path()).unwrap();
        assert_eq!(library.progress_previews().unwrap().get(&entry.id), Some(&preview));
        assert_eq!(library.books().unwrap()[0].progress, Some(progress.clone()));
        library.set_progress(&entry.id, progress).unwrap();
        assert!(!library.progress_previews().unwrap().contains_key(&entry.id));
    }

    #[test]
    fn image_only_chapter_keeps_a_recent_position_without_a_sentence() {
        let mut book = reader_epub::parse_epub(EPUB).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.clear();
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            chapter_id: book.chapters[0].id.clone(),
            sentence_index: 0,
            sentence_text: String::new(),
            updated_at_ms: 23,
            sentence_finished: false,
        };
        let indexed = reader_epub::speech_cursor::SpeechIndex::new(&book);
        let preview = ProgressPreview::for_indexed_position(&book, &indexed, 0, &progress).unwrap();
        assert_eq!(preview.book_percent, None);
        assert!(preview.matches(&progress));
        assert_eq!(ProgressPreview::for_recovered_position(&book, 0, &progress), Some(preview));
        assert!(ProgressPreview::for_position(&book, 0, &Progress { sentence_index: 1, ..progress }).is_none());
    }

    #[test]
    fn duplicate_heading_progress_and_legacy_preview_backfill_match_visible_sentences() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let mut book = reader_epub::parse_epub(EPUB).unwrap();
        book.chapters.truncate(1);
        let chapter = &mut book.chapters[0];
        chapter.title = "Intro".into();
        chapter.plain_text = "Intro. Intro A B C".into();
        let sentence = |text: &str, heading: bool| reader_epub::Sentence {
            id: String::new(), chapter_id: String::new(), text: text.into(),
            start_index: 0, end_index: 0, formatting: vec![],
            block_type: heading.then(|| "heading".into()), block_level: None,
            is_block_start: heading, is_block_end: false, spoken: None,
        };
        chapter.sentences = vec![sentence("Intro.", false), sentence("Intro", true),
            sentence("A", false), sentence("A", false), sentence("A", false)];
        assert!(reader_epub::speech_cursor::first_title_is_duplicate(chapter));
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            chapter_id: chapter.id.clone(), sentence_index: 2,
            sentence_text: "A".into(), updated_at_ms: 10, sentence_finished: false };
        let preview = ProgressPreview::for_position(&book, 0, &progress).unwrap();
        assert_eq!(preview.book_percent, Some(25));
        let entry = library.import_parsed(&book, 0, Some(progress.clone())).unwrap();
        // Simulate a preview written before visible-sentence accounting.
        let mut legacy = preview.clone();
        legacy.accounting_version = 0;
        legacy.book_percent = Some(40);
        assert!(!legacy.matches(&progress));
        let mut serialized = serde_json::to_value(&legacy).unwrap();
        serialized.as_object_mut().unwrap().remove("accountingVersion");
        let old_format: ProgressPreview = serde_json::from_value(serialized).unwrap();
        assert!(!old_format.matches(&progress));
        {
            let mut index = library.index.lock().unwrap();
            index.progress_previews.insert(entry.id.clone(), legacy);
            library.save(&index).unwrap();
        }
        let migrated = library.backfill_preview_bounded(&entry, 8 * 1024 * 1024, 16 * 1024 * 1024)
            .unwrap().unwrap();
        assert_eq!(migrated.book_percent, Some(25));
        assert!(migrated.matches(&progress));
        let reopened = Library::open(dir.path()).unwrap();
        assert_eq!(reopened.books().unwrap()[0].progress, Some(progress));
        assert_eq!(reopened.progress_previews().unwrap().get(&entry.id), Some(&migrated));
    }

    #[test]
    fn backfill_only_writes_for_unchanged_progress_and_survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let entry = library.import(EPUB, 0).unwrap();
        let book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter_index = book.chapters.iter().position(|chapter| !chapter.sentences.is_empty()).unwrap();
        let chapter = &book.chapters[chapter_index];
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false, chapter_id: chapter.id.clone(), sentence_index: 0,
            sentence_text: chapter.sentences[0].text.clone(), updated_at_ms: 10 };
        let preview = ProgressPreview::for_position(&book, chapter_index, &progress).unwrap();
        library.set_progress(&entry.id, progress.clone()).unwrap();
        assert!(library.backfill_progress_preview(&entry.id, &progress, preview.clone()).unwrap());
        assert!(!library.backfill_progress_preview(&entry.id, &progress, preview.clone()).unwrap());
        assert_eq!(Library::open(dir.path()).unwrap().progress_previews().unwrap().get(&entry.id), Some(&preview));
        let mut newer = progress.clone(); newer.updated_at_ms += 1;
        library.set_progress(&entry.id, newer.clone()).unwrap();
        assert!(!library.backfill_progress_preview(&entry.id, &progress, preview.clone()).unwrap());
        assert!(library.backfill_progress_preview(&entry.id, &newer, preview.clone()).is_err());
        assert!(library.progress_previews().unwrap().is_empty());
        library.remove(&entry.id).unwrap();
        assert!(!library.backfill_progress_preview(&entry.id, &progress, preview).unwrap());
    }

    #[test]
    fn backfill_rolls_back_if_index_write_fails() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let entry = library.import(EPUB, 0).unwrap();
        let book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter_index = book.chapters.iter().position(|chapter| !chapter.sentences.is_empty()).unwrap();
        let chapter = &book.chapters[chapter_index];
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false, chapter_id: chapter.id.clone(), sentence_index: 0,
            sentence_text: chapter.sentences[0].text.clone(), updated_at_ms: 10 };
        let preview = ProgressPreview::for_position(&book, chapter_index, &progress).unwrap();
        library.set_progress(&entry.id, progress.clone()).unwrap();
        fs::rename(dir.path().join("library.json"), dir.path().join("saved-index.json")).unwrap();
        fs::create_dir(dir.path().join("library.json")).unwrap();
        assert!(library.backfill_progress_preview(&entry.id, &progress, preview).is_err());
        assert!(library.progress_previews().unwrap().is_empty());
        assert_eq!(library.books().unwrap()[0].progress, Some(progress));
    }

    #[test]
    fn bounded_backfill_recovers_old_epub_and_json_without_changing_position() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter = book.chapters.iter().find(|chapter| !chapter.sentences.is_empty()).unwrap();
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false, chapter_id: chapter.id.clone(), sentence_index: 0,
            sentence_text: chapter.sentences[0].text.clone(), updated_at_ms: 10 };
        let epub = library.import(EPUB, 0).unwrap();
        library.set_progress(&epub.id, progress.clone()).unwrap();
        let mut old = epub.clone(); old.progress = Some(progress.clone());
        assert!(library.backfill_preview_bounded(&old, (EPUB.len() - 1) as u64, 16 * 1024 * 1024).is_err());
        assert!(library.backfill_preview_bounded(&old, EPUB.len() as u64, 0).is_err());
        assert!(library.progress_previews().unwrap().is_empty());
        let checks = std::cell::Cell::new(0);
        let cancelled = || { let n = checks.get() + 1; checks.set(n); n >= 5 };
        let _ = library.backfill_preview_bounded_and_cancel(&old, EPUB.len() as u64, 16 * 1024 * 1024, &cancelled);
        assert!(checks.get() >= 5);
        assert!(library.progress_previews().unwrap().is_empty());
        let preview = library.backfill_preview_bounded(&old, EPUB.len() as u64, 16 * 1024 * 1024).unwrap().unwrap();
        assert!(preview.matches(&progress));
        let mut newer = progress.clone(); newer.updated_at_ms += 1;
        library.set_progress(&epub.id, newer.clone()).unwrap();
        assert_eq!(library.backfill_preview_bounded(&old, u64::MAX, u64::MAX).unwrap(), None);
        assert_eq!(library.books().unwrap()[0].progress, Some(newer));

        let json = library.import_parsed(&book, 0, Some(progress.clone())).unwrap();
        library.set_progress(&json.id, progress.clone()).unwrap();
        let preview = library.backfill_preview_bounded(&json, 8 * 1024 * 1024, 16 * 1024 * 1024).unwrap().unwrap();
        assert!(preview.matches(&progress));
        assert_eq!(Library::open(dir.path()).unwrap().progress_previews().unwrap().get(&json.id), Some(&preview));
    }

    #[test]
    fn recovered_preview_matches_reader_completion_and_keeps_saved_identity() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let mut book = reader_epub::parse_epub(EPUB).unwrap();
        book.chapters.truncate(1);
        let chapter = &mut book.chapters[0];
        assert!(chapter.sentences.len() >= 3);
        chapter.sentences[0].text = "First unique sentence.".into();
        chapter.sentences[1].text = "Moved unique sentence.".into();
        chapter.sentences[2].text = "Last unique sentence.".into();
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            chapter_id: chapter.id.clone(), sentence_index: 0,
            sentence_text: chapter.sentences[1].text.clone(), updated_at_ms: 10, sentence_finished: true };
        assert_eq!(resolve_sentence_progress(chapter, &progress), 1);
        assert!(!progress.finished_at(chapter, 1));
        let entry = library.import_parsed(&book, 0, None).unwrap();
        library.set_progress(&entry.id, progress.clone()).unwrap();
        let mut saved = entry; saved.progress = Some(progress.clone());
        let preview = library.backfill_preview_bounded(&saved, 8 * 1024 * 1024, 16 * 1024 * 1024).unwrap().unwrap();
        let mut reader_position = progress.clone();
        reader_position.sentence_index = 1;
        reader_position.sentence_finished = false;
        let expected = ProgressPreview::for_position(&book, 0, &reader_position).unwrap();
        assert_eq!(preview.book_percent, expected.book_percent);
        assert!(preview.matches(&progress));
        assert_eq!(library.books().unwrap()[0].progress, Some(progress.clone()));
        assert_eq!(Library::open(dir.path()).unwrap().progress_previews().unwrap().get(&saved.id), Some(&preview));
        let imported_dir = tempfile::tempdir().unwrap();
        let imported_library = Library::open(imported_dir.path()).unwrap();
        let imported = imported_library.import_parsed(&book, 0, Some(progress.clone())).unwrap();
        assert_eq!(imported_library.progress_previews().unwrap().get(&imported.id), Some(&preview));

        let mut unchanged = progress;
        unchanged.sentence_index = 1;
        assert!(unchanged.finished_at(&book.chapters[0], 1));
        let recovered = ProgressPreview::for_recovered_position(&book, 0, &unchanged).unwrap();
        assert_eq!(recovered, ProgressPreview::for_position(&book, 0, &unchanged).unwrap());
        let mut old = recovered.clone(); old.accounting_version = 1;
        assert!(!old.matches(&unchanged));
    }

    #[test]
    fn preview_and_progress_roll_back_together_if_index_save_fails() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let entry = library.import(EPUB, 0).unwrap();
        let book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter_index = book.chapters.iter().position(|c| !c.sentences.is_empty()).unwrap();
        let chapter = &book.chapters[chapter_index];
        let original = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false, chapter_id: chapter.id.clone(), sentence_index: 0,
            sentence_text: chapter.sentences[0].text.clone(), updated_at_ms: 10 };
        let preview = ProgressPreview::for_position(&book, chapter_index, &original).unwrap();
        library.set_progress_with_preview(&entry.id, original.clone(), Some(preview.clone())).unwrap();
        let index_path = dir.path().join("library.json");
        fs::rename(&index_path, dir.path().join("saved-index.json")).unwrap();
        fs::create_dir(&index_path).unwrap(); // atomic rename over a directory fails
        let mut newer = original.clone(); newer.updated_at_ms = 20;
        let newer_preview = ProgressPreview::for_position(&book, chapter_index, &newer).unwrap();
        assert!(library.set_progress_with_preview(&entry.id, newer, Some(newer_preview)).is_err());
        assert_eq!(library.books().unwrap()[0].progress, Some(original));
        assert_eq!(library.progress_previews().unwrap().get(&entry.id), Some(&preview));
        assert!(library.remove(&entry.id).is_err());
        assert_eq!(library.progress_previews().unwrap().get(&entry.id), Some(&preview));
        assert_eq!(library.books().unwrap().len(), 1);
    }

    #[test]
    fn parsed_import_rolls_back_preview_when_index_save_fails() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter = book.chapters.iter().find(|chapter| !chapter.sentences.is_empty()).unwrap();
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false, chapter_id: chapter.id.clone(), sentence_index: 0,
            sentence_text: chapter.sentences[0].text.clone(), updated_at_ms: 10 };
        fs::create_dir(dir.path().join("library.json")).unwrap();
        assert!(library.import_parsed(&book, 0, Some(progress)).is_err());
        assert!(library.books().unwrap().is_empty());
        assert!(library.progress_previews().unwrap().is_empty());
    }

    #[test]
    fn thumbnail_cache_is_bounded_book_scoped_and_removed_with_book() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let entry = library.import(EPUB, 0).unwrap();
        assert_eq!(library.read_cover_thumbnail(&entry.id).unwrap(), None);
        assert!(library.store_cover_thumbnail("../outside", &[0xff, 0xd8, 0xff]).is_err());
        assert!(library.store_cover_thumbnail(&entry.id, b"not jpeg").is_err());
        assert!(library.store_cover_thumbnail(&entry.id, &vec![0xff; MAX_COVER_THUMBNAIL_BYTES + 1]).is_err());
        let jpeg = [0xff, 0xd8, 0xff, 0xd9];
        library.store_cover_thumbnail(&entry.id, &jpeg).unwrap();
        assert_eq!(library.read_cover_thumbnail(&entry.id).unwrap(), Some(jpeg.to_vec()));
        let path = dir.path().join("covers").join(format!("{}.jpg", entry.id));
        fs::write(&path, vec![0xff; MAX_COVER_THUMBNAIL_BYTES + 1]).unwrap();
        assert_eq!(library.read_cover_thumbnail(&entry.id).unwrap(), None);
        library.store_cover_thumbnail(&entry.id, &jpeg).unwrap();
        library.remove(&entry.id).unwrap();
        assert!(!path.exists());
        assert!(library.read_cover_thumbnail(&entry.id).is_err());
        assert!(library.store_cover_thumbnail(&entry.id, &jpeg).is_err());
    }

    #[test]
    fn reading_a_book_does_not_hold_the_library_lock() {
        use std::sync::{Arc, mpsc};
        use std::time::Duration;
        let dir = tempfile::tempdir().unwrap();
        let library = Arc::new(Library::open(dir.path()).unwrap());
        let book = library.import(EPUB, 0).unwrap();
        let (opened_tx, opened_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let read_library = library.clone();
        let id = book.id.clone();
        let reader = std::thread::spawn(move || {
            let mut file = read_library.open_book_file(&id).unwrap();
            opened_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            let mut result = Vec::new();
            file.read_to_end(&mut result).unwrap();
            result
        });
        opened_rx.recv().unwrap();
        let (saved_tx, saved_rx) = mpsc::channel();
        let save_library = library.clone();
        let saver = std::thread::spawn(move || {
            let result = save_library.set_progress(
                &book.id,
                Progress {
                    #[cfg(feature = "completed-chapter-clock")]
                    completed_chapter_ms: None,
                    sentence_finished: false,
                    chapter_id: "c1".into(),
                    sentence_index: 0,
                    sentence_text: "Example".into(),
                    updated_at_ms: 1,
                },
            );
            saved_tx.send(result).unwrap();
        });
        // Always release the reader before joining, even on failure.
        let saved = saved_rx.recv_timeout(Duration::from_secs(5));
        release_tx.send(()).unwrap();
        assert_eq!(reader.join().unwrap(), EPUB);
        saver.join().unwrap();
        saved
            .expect("progress was blocked by the open reader")
            .unwrap();
    }

    #[test]
    fn a_place_saved_before_note_markers_were_kept_apart_is_found() {
        let mut book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter = &mut book.chapters[0];
        assert!(chapter.sentences.len() >= 3);
        chapter.sentences[0].text = "first".into();
        chapter.sentences[1].text = "moved".into();
        chapter.sentences[2].text = "last".into();
        chapter.sentences[2].text = "He wrote about listening.¹⁶".into();
        chapter.sentences[2].spoken = Some("He wrote about listening.      ".into());
        for saved in ["He wrote about listening.16", "He wrote about listening. 16", "He wrote about listening.16 The next sentence was joined to it."] {
            let progress = Progress {
                #[cfg(feature = "completed-chapter-clock")]
                completed_chapter_ms: None,
                sentence_finished: false,
                chapter_id: chapter.id.clone(),
                sentence_index: 0,
                sentence_text: saved.into(),
                updated_at_ms: 0,
            };
            assert_eq!(resolve_sentence_progress(chapter, &progress), 2, "{saved}");
        }
    }

    #[test]
    fn progress_recovers_only_a_unique_exact_sentence_match() {
        let mut book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter = &mut book.chapters[0];
        assert!(chapter.sentences.len() >= 3);
        chapter.sentences[0].text = "first".into();
        chapter.sentences[1].text = "moved".into();
        chapter.sentences[2].text = "last".into();
        let progress = |sentence_index, text: &str| Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false,
            chapter_id: chapter.id.clone(),
            sentence_index,
            sentence_text: text.into(),
            updated_at_ms: 0,
        };
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "moved")), 1);
        assert_eq!(resolve_sentence_progress(chapter, &progress(2, "last")), 2);
        assert_eq!(
            resolve_sentence_progress(chapter, &progress(2, "missing")),
            2
        );
        assert_eq!(
            resolve_sentence_progress(chapter, &progress(usize::MAX, "missing")),
            chapter.sentences.len() - 1
        );
        assert_eq!(resolve_sentence_progress(chapter, &progress(2, "")), 2);
        chapter.sentences[1].text = "“Dr. Lee is here.”".into();
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "“Dr.")), 1);
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "Lee is here.”")), 1);
        chapter.sentences[1].text = "次です。".into();
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "次です。終わり。")), 1);
        chapter.sentences[1].text = "次です。続き。".into();
        chapter.sentences[2].text = "次です。別です。".into();
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "次です。")), 0);
        chapter.sentences[2].text = "last".into();
        // Unique word-internal and short common fragments are not reliable
        // evidence that the reader was at a different sentence.
        chapter.sentences[1].text = "Homework begins.".into();
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "Home")), 0);
        chapter.sentences[1].text = "Longstandingexample begins.".into();
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "Longstanding")), 0);
        chapter.sentences[1].text = "Walk home today.".into();
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "Walk")), 0);
        chapter.sentences[1].text = "The extraordinarily long beginning continues.".into();
        assert_eq!(resolve_sentence_progress(chapter, &progress(0, "The extraordinarily long beginning")), 1);
        chapter.sentences[1].text = "moved".into();
        chapter.sentences[2].text = "moved".into();
        let duplicate = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false,
            chapter_id: chapter.id.clone(),
            sentence_index: 0,
            sentence_text: "moved".into(),
            updated_at_ms: 0,
        };
        assert_eq!(resolve_sentence_progress(chapter, &duplicate), 0);
        let exact = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false,
            sentence_index: 2,
            ..duplicate
        };
        assert_eq!(resolve_sentence_progress(chapter, &exact), 2);
        chapter.sentences.clear();
        assert_eq!(resolve_sentence_progress(chapter, &exact), 0);
    }

    #[test]
    #[cfg(feature = "completed-chapter-clock")]
    fn saved_chapter_clock_requires_the_confirmed_last_sentence() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let entry = library.import(EPUB, 10).unwrap();
        let mut book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter = book.chapters.iter_mut().find(|chapter| chapter.sentences.len() > 1).unwrap();
        let last = chapter.sentences.len() - 1;
        let mut progress = Progress {
            chapter_id: chapter.id.clone(),
            sentence_index: last,
            sentence_text: chapter.sentences[last].text.clone(),
            updated_at_ms: 20,
            sentence_finished: true,
            completed_chapter_ms: None,
        };
        let json = serde_json::to_value(&progress).unwrap();
        assert!(json.get("completedChapterMs").is_none());
        let old: Progress = serde_json::from_value(json).unwrap();
        assert!(old.finished_at(chapter, last));
        assert_eq!(old.chapter_completion_ms(chapter, last), None);

        progress.completed_chapter_ms = Some(1234);
        library.set_progress(&entry.id, progress).unwrap();
        drop(library);
        let library = Library::open(dir.path()).unwrap();
        let mut restored = library.books().unwrap().pop().unwrap().progress.unwrap();
        assert_eq!(restored.chapter_completion_ms(chapter, last), Some(1234));
        chapter.sentences[last].text.push_str(" changed");
        assert_eq!(restored.chapter_completion_ms(chapter, last), None);
        restored.sentence_finished = false;
        restored.sentence_text = chapter.sentences[last].text.clone();
        assert_eq!(restored.chapter_completion_ms(chapter, last), None);
        restored.sentence_finished = true;
        restored.sentence_index = last - 1;
        restored.sentence_text = chapter.sentences[last - 1].text.clone();
        assert!(restored.finished_at(chapter, last - 1));
        assert_eq!(restored.chapter_completion_ms(chapter, last - 1), None);
    }

    #[test]
    fn persists_book_and_progress_without_duplicate_imports() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let book = library.import(EPUB, 10).unwrap();
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false,
            chapter_id: "c1".into(),
            sentence_index: 3,
            sentence_text: "Example".into(),
            updated_at_ms: 20,
        };
        library.set_progress(&book.id, progress.clone()).unwrap();
        assert_eq!(
            library.import(EPUB, 30).unwrap().progress,
            Some(progress.clone())
        );
        drop(library);
        let reopened = Library::open(dir.path()).unwrap();
        assert_eq!(reopened.books().unwrap().len(), 1);
        assert_eq!(reopened.books().unwrap()[0].progress, Some(progress));
        assert_eq!(reopened.read_book(&book.id).unwrap(), EPUB);
    }

    #[test]
    fn completed_sentence_survives_reopen_and_requires_matching_text() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let entry = library.import(EPUB, 0).unwrap();
        let mut book = reader_epub::parse_epub(EPUB).unwrap();
        let chapter_index = book.chapters.iter().rposition(|c| !c.sentences.is_empty()).unwrap();
        let chapter = &book.chapters[chapter_index];
        let sentence = chapter.sentences.len() - 1;
        let mut progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            chapter_id: chapter.id.clone(), sentence_index: sentence,
            sentence_text: chapter.sentences[sentence].text.clone(), updated_at_ms: 1, sentence_finished: true };
        let preview = ProgressPreview::for_position(&book, chapter_index, &progress).unwrap();
        assert_eq!(preview.book_percent, Some(100));
        library.set_progress_with_preview(&entry.id, progress.clone(), Some(preview.clone())).unwrap();
        drop(library);
        let reopened = Library::open(dir.path()).unwrap();
        assert_eq!(reopened.books().unwrap()[0].progress, Some(progress.clone()));
        assert_eq!(reopened.progress_previews().unwrap().get(&entry.id), Some(&preview));
        assert!(progress.finished_at(&book.chapters[chapter_index], sentence));
        book.chapters[chapter_index].sentences[sentence].text.push('x');
        assert!(!progress.finished_at(&book.chapters[chapter_index], sentence));
        assert_ne!(ProgressPreview::for_position(&book, chapter_index, &progress).unwrap().book_percent, Some(100));
        progress.sentence_finished = false;
        assert!(!preview.matches(&progress));
        let legacy = r#"{"chapterId":"old","sentenceIndex":0,"sentenceText":"text","updatedAtMs":1}"#;
        assert!(!serde_json::from_str::<Progress>(legacy).unwrap().sentence_finished);
    }

    #[test]
    fn long_book_preview_does_not_round_unfinished_last_sentence_to_complete() {
        let mut book = reader_epub::parse_epub(EPUB).unwrap();
        book.chapters.truncate(1);
        let chapter = &mut book.chapters[0];
        chapter.sentences = (0..300).map(|i| reader_epub::Sentence {
            id: format!("s{i}"), chapter_id: chapter.id.clone(), text: format!("Sentence {i}."),
            start_index: 0, end_index: 0, formatting: vec![], block_type: None,
            block_level: None, is_block_start: true, is_block_end: true, spoken: None,
        }).collect();
        let mut progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            chapter_id: chapter.id.clone(), sentence_index: 299,
            sentence_text: chapter.sentences[299].text.clone(), updated_at_ms: 1, sentence_finished: false };
        assert_eq!(ProgressPreview::for_position(&book, 0, &progress).unwrap().book_percent, Some(99));
        progress.sentence_finished = true;
        assert_eq!(ProgressPreview::for_position(&book, 0, &progress).unwrap().book_percent, Some(100));
    }

    #[test]
    fn reimport_restores_missing_epub_and_preserves_progress() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let book = library.import(EPUB, 10).unwrap();
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false, chapter_id: "c1".into(), sentence_index: 2,
            sentence_text: "Saved sentence".into(), updated_at_ms: 42 };
        library.set_progress(&book.id, progress.clone()).unwrap();
        let path = dir.path().join("books").join(format!("{}.epub", book.id));
        fs::remove_file(&path).unwrap();
        assert_eq!(library.import(EPUB, 99).unwrap().progress, Some(progress.clone()));
        drop(library);
        let reopened = Library::open(dir.path()).unwrap();
        assert_eq!(reopened.read_book(&book.id).unwrap(), EPUB);
        assert_eq!(reopened.books().unwrap()[0].progress, Some(progress));
    }

    #[test]
    fn reimport_restores_missing_parsed_book_and_rejects_nonfile() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let parsed = reader_epub::parse_epub(EPUB).unwrap();
        let entry = library.import_parsed(&parsed, 10, None).unwrap();
        let path = dir.path().join("books").join(format!("{}.json", entry.id));
        let expected = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(library.import_parsed(&parsed, 20, None).unwrap(), entry);
        assert_eq!(library.read_book(&entry.id).unwrap(), expected);
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(library.import_parsed(&parsed, 30, None).is_err());
        assert_eq!(library.books().unwrap(), vec![entry]);
    }

    #[test]
    fn rejects_invalid_book_and_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        assert!(library.import(b"bad epub", 0).is_err());
        assert!(library.read_book("../../library.json").is_err());
        assert!(library.books().unwrap().is_empty());
    }

    #[test]
    fn keeps_a_corrupted_index_under_another_name() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("library.json"), b"not json").unwrap();
        assert!(Library::open(dir.path()).is_ok());
        assert_eq!(
            fs::read(dir.path().join("library.damaged-1.json")).unwrap(),
            b"not json"
        );
    }

    #[test]
    fn remove_updates_index_and_deletes_book() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let book = library.import(EPUB, 0).unwrap();
        library.remove(&book.id).unwrap();
        assert!(library.books().unwrap().is_empty());
        assert!(
            !dir.path()
                .join("books")
                .join(format!("{}.epub", book.id))
                .exists()
        );
        assert!(
            Library::open(dir.path())
                .unwrap()
                .books()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn preserves_converted_web_document_and_progress() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let parsed = reader_epub::parse_epub(EPUB).unwrap();
        let progress = Progress {
            #[cfg(feature = "completed-chapter-clock")]
            completed_chapter_ms: None,
            sentence_finished: false,
            chapter_id: parsed.chapters[0].id.clone(),
            sentence_index: 0,
            sentence_text: parsed.chapters[0].sentences[0].text.clone(),
            updated_at_ms: 7,
        };
        let entry = library
            .import_parsed(&parsed, 5, Some(progress.clone()))
            .unwrap();
        assert_eq!(entry.format, BookFormat::ParsedJson);
        let preview = library.progress_previews().unwrap().get(&entry.id).cloned().unwrap();
        assert!(preview.matches(&progress));
        assert_eq!(Library::open(dir.path()).unwrap().progress_previews().unwrap().get(&entry.id), Some(&preview));
        let restored: reader_epub::Book =
            serde_json::from_slice(&library.read_book(&entry.id).unwrap()).unwrap();
        assert_eq!(
            restored.chapters[0].sentences[0].text,
            progress.sentence_text
        );
        assert_eq!(
            Library::open(dir.path()).unwrap().books().unwrap()[0].progress,
            Some(progress)
        );
        library.remove(&entry.id).unwrap();
        assert!(
            !dir.path()
                .join("books")
                .join(format!("{}.json", entry.id))
                .exists()
        );
    }
}
