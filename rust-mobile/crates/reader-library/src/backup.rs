//! The whole library in one ZIP file: books, reading positions and settings.
//!
//! An imported file is untrusted. No name in it is used as a path, and each book
//! must match its content hash and be readable before it enters the library.
use crate::{BookEntry, BookFormat, Library, Progress, ProgressPreview, sync_directory, valid_id};
use reader_epub::problem::{BACKUP_DAMAGED, BACKUP_TOO_LARGE, BACKUP_TOO_NEW};
use reader_epub::zip::{CompressionMethod, ZipArchive, ZipWriter, result::ZipError, write::SimpleFileOptions};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::Path,
};

const MANIFEST: &str = "narrator-backup.json";
const SETTINGS: &str = "settings.json";
const FORMAT: &str = "narrator-library-backup";
const VERSION: u32 = 1;
const MAX_ENTRIES: usize = 50_000;
const MAX_MANIFEST: u64 = 32 * 1024 * 1024;
const MAX_SETTINGS: u64 = 1024 * 1024;
/// More than an EPUB can hold under the import limits.
const MAX_BOOK: u64 = 300 * 1024 * 1024;
const MAX_TOTAL: u64 = 64 * 1024 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: String,
    version: u32,
    books: Vec<BookEntry>,
    #[serde(default)]
    progress_previews: HashMap<String, ProgressPreview>,
    #[serde(default)]
    web_preferences: Option<serde_json::Value>,
}

/// The result of an export.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupReport {
    pub books: usize,
    /// Titles left out because the stored file is missing or damaged.
    pub skipped: Vec<String>,
}

/// The result of an import.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub added: usize,
    pub already_present: usize,
    /// Books already in the library that took a newer position from the backup.
    pub positions_updated: usize,
    /// Titles (or "Settings") that the backup holds only in damaged form.
    pub damaged: Vec<String>,
    /// The settings text given to the export, unchanged. It is valid JSON, but
    /// its values are as untrusted as the rest of the file.
    pub settings: Option<String>,
}

impl BackupReport {
    /// One or two sentences to show to the reader.
    pub fn message(&self) -> String {
        let saved = if self.books == 1 { "Backed up 1 book.".into() } else { format!("Backed up {} books.", self.books) };
        if self.skipped.is_empty() { saved } else { format!("{saved} Damaged and left out: {}.", titles(&self.skipped)) }
    }
}

impl RestoreReport {
    /// A few short sentences to show to the reader.
    pub fn message(&self) -> String {
        let mut parts = vec![match self.added { 1 => "Added 1 book.".into(), added => format!("Added {added} books.") }];
        match self.already_present {
            0 => {}
            1 => parts.push("1 was already here.".into()),
            present => parts.push(format!("{present} were already here.")),
        }
        match self.positions_updated {
            0 => {}
            1 => parts.push("1 book moved to a newer reading position.".into()),
            count => parts.push(format!("{count} books moved to a newer reading position.")),
        }
        if !self.damaged.is_empty() { parts.push(format!("Damaged and left out: {}.", titles(&self.damaged))); }
        parts.join(" ")
    }
}

/// A few titles by name and the rest as a number.
fn titles(all: &[String]) -> String {
    let named = all.iter().take(3).map(String::as_str).collect::<Vec<_>>().join(", ");
    if all.len() > 3 { format!("{named} and {} more", all.len() - 3) } else { named }
}

/// Whether a file is a Narrator backup. Reads only the ZIP's own file list.
pub fn is_backup(mut file: impl Read + Seek) -> bool {
    let mut start = [0; 4];
    file.rewind().is_ok() && file.read_exact(&mut start).is_ok() && start == *b"PK\x03\x04"
        && ZipArchive::new(file).is_ok_and(|zip| zip.index_for_name(MANIFEST).is_some())
}

fn book_path(entry: &BookEntry) -> String { format!("books/{}.{}", entry.id, entry.format.extension()) }

fn damaged(error: impl std::fmt::Display) -> String { format!("{BACKUP_DAMAGED}: {error}") }

impl Library {
    /// Write every book, its reading position and optional settings (a JSON
    /// text) to one ZIP. Books are copied in pieces, straight from their files.
    /// After an error the output is incomplete and should be deleted.
    pub fn export_backup(&self, output: impl Write, settings: Option<&str>) -> Result<BackupReport, String> {
        if let Some(settings) = settings {
            if settings.len() as u64 > MAX_SETTINGS { return Err("settings are too large to back up".into()); }
            serde_json::from_str::<serde::de::IgnoredAny>(settings).map_err(|e| format!("invalid settings: {e}"))?;
        }
        let mut manifest = {
            let index = self.index.lock().map_err(|_| "library lock poisoned")?;
            Manifest { format: FORMAT.into(), version: VERSION, books: index.books.clone(),
                progress_previews: index.progress_previews.clone(), web_preferences: index.web_preferences.clone() }
        };
        let packed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let mut report = BackupReport::default();
        let mut zip = ZipWriter::new_stream(output);
        let failed = |e: ZipError| format!("could not write backup: {e}");
        let mut kept = Vec::with_capacity(manifest.books.len());
        for entry in std::mem::take(&mut manifest.books) {
            // Check the file first: a stream cannot take a damaged book back.
            // The open handle stays valid if the book is removed meanwhile.
            let checked = self.open_book_file(&entry.id).ok().and_then(|mut file| {
                let size = hash_matches(&mut file, &entry.id)?;
                file.rewind().ok()?;
                Some((file, size))
            });
            let Some((mut file, size)) = checked else { report.skipped.push(entry.title); continue; };
            // An EPUB is compressed already.
            zip.start_file(book_path(&entry), if entry.format == BookFormat::Epub { stored } else { packed }).map_err(failed)?;
            let copied = io::copy(&mut file, &mut zip).map_err(|e| format!("could not write backup: {e}"))?;
            if copied != size { return Err("could not write backup: a stored book changed".into()); }
            kept.push(entry);
        }
        report.books = kept.len();
        manifest.progress_previews.retain(|id, _| kept.iter().any(|entry| entry.id == *id));
        manifest.books = kept;
        let manifest = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
        let texts = [(SETTINGS, settings.map(str::as_bytes)), (MANIFEST, Some(manifest.as_slice()))];
        for (name, text) in texts {
            let Some(text) = text else { continue; };
            zip.start_file(name, packed).map_err(failed)?;
            zip.write_all(text).map_err(|e| format!("could not write backup: {e}"))?;
        }
        zip.finish().map_err(failed)?.into_inner().flush().map_err(|e| format!("could not write backup: {e}"))?;
        Ok(report)
    }

    /// Merge a backup into this library. Books that are already present are not
    /// added again, and the newer reading position is kept. After an error the
    /// library is unchanged; a damaged book is only left out and reported.
    pub fn import_backup(&self, input: impl Read + Seek) -> Result<RestoreReport, String> {
        let _one_at_a_time = self.restoring.lock().map_err(|_| "library lock poisoned")?;
        let mut zip = ZipArchive::new(input).map_err(damaged)?;
        if zip.len() > MAX_ENTRIES { return Err(BACKUP_TOO_LARGE.into()); }
        if zip.has_duplicate_names() { return Err(damaged("duplicate entry")); }
        let manifest = read_manifest(&mut zip)?;
        let mut report = RestoreReport::default();
        match zip.index_for_name(SETTINGS).map(|_| read_small(&mut zip, SETTINGS, MAX_SETTINGS)) {
            None => {}
            Some(Err(error)) if error == BACKUP_TOO_LARGE => return Err(error),
            Some(text) => match text.ok().and_then(|text| String::from_utf8(text).ok())
                .filter(|text| serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok()) {
                Some(text) => report.settings = Some(text),
                None => report.damaged.push("Settings".into()),
            },
        }
        // Unfinished files stay outside the books directory. A crash can leave
        // some behind; the next import removes them.
        let staging = self.root.join("restoring");
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        let result = self.merge(&mut zip, manifest, &staging, &mut report);
        let _ = fs::remove_dir_all(&staging);
        result.map(|()| report)
    }

    fn merge<R: Read + Seek>(&self, zip: &mut ZipArchive<R>, manifest: Manifest, staging: &Path, report: &mut RestoreReport) -> Result<(), String> {
        let present: HashSet<String> = self.books()?.into_iter()
            .filter(|entry| self.root.join(book_path(entry)).is_file()).map(|entry| entry.id).collect();
        let mut staged = HashSet::new();
        let mut total = 0;
        let mut reason = None;
        for entry in manifest.books.iter().filter(|entry| !present.contains(&entry.id)) {
            match stage(zip, entry, &staging.join(&entry.id), &mut total) {
                Ok(()) => { staged.insert(entry.id.clone()); }
                Err(StageError::Damaged(error)) => { report.damaged.push(entry.title.clone()); reason.get_or_insert(error); }
                Err(StageError::Failed(error)) => return Err(error),
            }
        }
        let mut index = self.index.lock().map_err(|_| "library lock poisoned")?;
        let mut next = index.clone();
        let mut placed = Vec::new();
        let result = (|| {
            for entry in manifest.books {
                let preview = manifest.progress_previews.get(&entry.id)
                    .filter(|preview| entry.progress.as_ref().is_some_and(|progress| preview.matches(progress))).cloned();
                let position = next.books.iter().position(|current| current.id == entry.id);
                if position.is_none() && !staged.contains(&entry.id) { continue; }
                // The library may have gained or lost this book since the check above.
                let format = position.map_or(entry.format, |position| next.books[position].format);
                let path = self.root.join("books").join(format!("{}.{}", entry.id, format.extension()));
                if staged.contains(&entry.id) && format == entry.format && (position.is_none() || !path.exists()) {
                    fs::rename(staging.join(&entry.id), &path).map_err(|e| e.to_string())?;
                    placed.push(path);
                }
                match position {
                    Some(position) => {
                        report.already_present += 1;
                        let current = &mut next.books[position].progress;
                        if entry.progress.is_some() && updated(&entry.progress) > updated(current) {
                            *current = entry.progress;
                            report.positions_updated += 1;
                            match preview {
                                Some(preview) => { next.progress_previews.insert(entry.id, preview); }
                                None => { next.progress_previews.remove(&entry.id); }
                            }
                        }
                    }
                    None => {
                        report.added += 1;
                        if let Some(preview) = preview { next.progress_previews.insert(entry.id.clone(), preview); }
                        next.books.push(entry);
                    }
                }
            }
            if report.added + report.already_present == 0 {
                if let Some(reason) = reason { return Err(damaged(reason)); }
            }
            if next.web_preferences.is_none() { next.web_preferences = manifest.web_preferences; }
            sync_directory(&self.root.join("books"));
            self.save(&next)
        })();
        match result {
            Ok(()) => *index = next,
            Err(_) => for path in placed { let _ = fs::remove_file(path); },
        }
        result
    }
}

/// A position without a time is still newer than no position.
fn updated(progress: &Option<Progress>) -> Option<u64> { progress.as_ref().map(|progress| progress.updated_at_ms) }

/// The size of a file whose content has this hash and may be put in a backup.
fn hash_matches(file: &mut File, id: &str) -> Option<u64> {
    let mut hasher = Sha256::new();
    let size = io::copy(&mut file.take(MAX_BOOK + 1), &mut hasher).ok()?;
    (size <= MAX_BOOK && format!("{:x}", hasher.finalize()) == id).then_some(size)
}

fn read_small<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    let file = zip.by_name(name).map_err(damaged)?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(damaged)?;
    if bytes.len() as u64 > limit { return Err(BACKUP_TOO_LARGE.into()); }
    Ok(bytes)
}

fn read_manifest<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Result<Manifest, String> {
    let bytes = read_small(zip, MANIFEST, MAX_MANIFEST)?;
    // A newer version may differ in everything but these two fields.
    #[derive(Deserialize)]
    struct Header { format: String, version: u32 }
    let header: Header = serde_json::from_slice(&bytes).map_err(damaged)?;
    if header.format != FORMAT || header.version == 0 { return Err(damaged("unknown format")); }
    if header.version > VERSION { return Err(format!("{BACKUP_TOO_NEW} {}", header.version)); }
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(damaged)?;
    let mut ids = HashSet::new();
    if !manifest.books.iter().all(|entry| valid_id(&entry.id) && ids.insert(entry.id.as_str())) {
        return Err(damaged("invalid or repeated book id"));
    }
    Ok(manifest)
}

/// Damage concerns one book in the backup. Other failures stop the import.
enum StageError { Damaged(String), Failed(String) }

/// Unpack one book to a temporary file and check it.
fn stage<R: Read + Seek>(zip: &mut ZipArchive<R>, entry: &BookEntry, path: &Path, total: &mut u64) -> Result<(), StageError> {
    use StageError::{Damaged, Failed};
    let mut source = zip.by_name(&book_path(entry)).map_err(|e| Damaged(e.to_string()))?;
    let mut file = File::create(path).map_err(|e| Failed(e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut size = 0;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let count = match source.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(Damaged(e.to_string())),
        };
        // Count what is really unpacked, whatever size the ZIP declares.
        size += count as u64;
        *total += count as u64;
        if size > MAX_BOOK || *total > MAX_TOTAL { return Err(Failed(BACKUP_TOO_LARGE.into())); }
        hasher.update(&buffer[..count]);
        file.write_all(&buffer[..count]).map_err(|e| Failed(e.to_string()))?;
    }
    if format!("{:x}", hasher.finalize()) != entry.id { return Err(Damaged("checksum mismatch".into())); }
    file.sync_all().map_err(|e| Failed(e.to_string()))?;
    let open = || File::open(path).map(io::BufReader::new).map_err(|e| Failed(e.to_string()));
    match entry.format {
        BookFormat::Epub => reader_epub::read_title_and_author(open()?).map(|_| ()).map_err(Damaged),
        BookFormat::ParsedJson => serde_json::from_reader::<_, reader_epub::Book>(open()?).map_err(|e| Damaged(e.to_string()))?
            .is_consistent().then_some(()).ok_or_else(|| Damaged("inconsistent book".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::{BackupReport, RestoreReport};

    #[test]
    fn reports_read_as_sentences() {
        assert_eq!(BackupReport { books: 1, skipped: vec![] }.message(), "Backed up 1 book.");
        let skipped = ["A", "B", "C", "D", "E"].map(String::from).to_vec();
        assert_eq!(BackupReport { books: 2, skipped }.message(), "Backed up 2 books. Damaged and left out: A, B, C and 2 more.");
        assert_eq!(RestoreReport { added: 3, already_present: 1, positions_updated: 1, ..Default::default() }.message(),
            "Added 3 books. 1 was already here. 1 book moved to a newer reading position.");
    }
}
