//! Opening the library index when its file is missing or damaged.
use crate::{BookEntry, BookFormat, Index, atomic_write, save_index, valid_id};
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufReader},
    path::Path,
    time::UNIX_EPOCH,
};

pub(crate) const INDEX: &str = "library.json";
/// Written after every change, so it is as recent as the index itself.
pub(crate) const LAST_GOOD: &str = "library.json.bak";

/// What was needed to open the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery {
    /// The last good copy of the index was used.
    LastGoodCopy,
    /// The index was made again from the stored books. Reading positions are
    /// lost, and `unreadable` counts stored files that could not be listed.
    Rebuilt { books: usize, unreadable: usize },
}

impl Recovery {
    /// One or two sentences to show to the reader.
    pub fn message(self) -> String {
        match self {
            Self::LastGoodCopy => "Your library list was damaged and has been restored from its last good copy.".into(),
            Self::Rebuilt { books: 0, .. } => "Your library list was damaged and no stored books could be found, so please add your books again.".into(),
            Self::Rebuilt { books, unreadable } => {
                let found = if books == 1 { "1 stored book".into() } else { format!("{books} stored books") };
                let lost = match unreadable {
                    0 => String::new(),
                    1 => " 1 book could not be read and must be added again.".into(),
                    count => format!(" {count} books could not be read and must be added again."),
                };
                format!("Your library list was damaged and has been rebuilt from {found}. Reading positions could not be recovered.{lost}")
            }
        }
    }
}

enum Stored { Good(Index), Missing, Damaged }

/// An error means that the file must be left alone: it belongs to a newer
/// version of the app, or storage cannot be read at the moment.
fn read(path: &Path) -> Result<Stored, String> {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Stored::Missing),
        // A failed storage block (EIO) is damage that a retry does not repair.
        Err(e) if cfg!(unix) && e.raw_os_error() == Some(5) => return Ok(Stored::Damaged),
        Err(e) => return Err(e.to_string()),
    };
    #[derive(Deserialize)]
    struct Version { version: u32 }
    match serde_json::from_slice::<Version>(&data) {
        Ok(Version { version }) if version > 1 => return Err(format!("unsupported library version {version}")),
        Ok(Version { version: 1 }) => {}
        _ => return Ok(Stored::Damaged),
    }
    Ok(serde_json::from_slice(&data).map_or(Stored::Damaged, Stored::Good))
}

pub(crate) fn load(root: &Path) -> Result<(Index, Option<Recovery>), String> {
    let (path, copy_path) = (root.join(INDEX), root.join(LAST_GOOD));
    let current = read(&path)?;
    if let Stored::Good(index) = current {
        // The first start after an update has no copy yet.
        if matches!(read(&copy_path), Ok(Stored::Missing | Stored::Damaged)) {
            if let Ok(bytes) = serde_json::to_vec(&index) { let _ = atomic_write(&copy_path, &bytes); }
        }
        return Ok((index, None));
    }
    let copy = read(&copy_path)?;
    let intact = matches!((&current, &copy), (Stored::Missing, Stored::Missing));
    let mut kept = true;
    if matches!(current, Stored::Damaged) { kept &= set_aside(root, &path); }
    let (index, recovery) = match copy {
        Stored::Good(index) => (index, Recovery::LastGoodCopy),
        copy => {
            if matches!(copy, Stored::Damaged) { kept &= set_aside(root, &copy_path); }
            let (books, unreadable) = stored_books(root)?;
            // A new library, not a damaged one.
            if intact && books.is_empty() && unreadable == 0 { return Ok((Index { version: 1, ..Default::default() }, None)); }
            let recovery = Recovery::Rebuilt { books: books.len(), unreadable };
            (Index { version: 1, books, ..Default::default() }, recovery)
        }
    };
    // Saving can fail on full storage. The library still works from memory, and
    // the next start repeats the recovery.
    if kept { let _ = save_index(root, &index); }
    Ok((index, Some(recovery)))
}

/// Keep a damaged file for a later look instead of overwriting it.
fn set_aside(root: &Path, path: &Path) -> bool {
    (1..1000).map(|n| root.join(format!("library.damaged-{n}.json"))).find(|to| fs::symlink_metadata(to).is_err())
        .is_some_and(|to| fs::rename(path, to).is_ok())
}

/// Entries for every stored book, in the order they were added, and the number
/// of stored files that cannot be listed.
fn stored_books(root: &Path) -> Result<(Vec<BookEntry>, usize), String> {
    let mut books = Vec::new();
    let mut unreadable = 0;
    let mut seen = HashSet::new();
    for file in fs::read_dir(root.join("books")).map_err(|e| e.to_string())? {
        let file = file.map_err(|e| e.to_string())?;
        let name = file.file_name();
        let Some((id, extension)) = name.to_str().and_then(|name| name.split_once('.')) else { continue; };
        let format = match extension { "epub" => BookFormat::Epub, "json" => BookFormat::ParsedJson, _ => continue };
        if !valid_id(id) || seen.contains(id) { continue; }
        let Ok((title, author)) = title_and_author(&file.path(), format) else { unreadable += 1; continue; };
        seen.insert(id.to_owned());
        let added_at_ms = file.metadata().and_then(|data| data.modified()).ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |time| time.as_millis() as u64);
        books.push(BookEntry { id: id.into(), title, author, added_at_ms, progress: None, format });
    }
    books.sort_by(|a, b| (a.added_at_ms, &a.id).cmp(&(b.added_at_ms, &b.id)));
    Ok((books, unreadable))
}

fn title_and_author(path: &Path, format: BookFormat) -> Result<(String, String), String> {
    #[derive(Deserialize)]
    struct Names { title: String, author: String }
    let file = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    match format {
        BookFormat::Epub => reader_epub::read_title_and_author(file),
        BookFormat::ParsedJson => serde_json::from_reader::<_, Names>(file)
            .map(|names| (names.title, names.author)).map_err(|e| format!("invalid stored book: {e}")),
    }
}
