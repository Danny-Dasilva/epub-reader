use reader_epub::zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
use reader_library::{BookFormat, Library, Problem, Progress, ProgressPreview, Recovery, is_backup};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Cursor, Read, Write},
    path::Path,
};

fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(name.as_str(), SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn unzip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len()).map(|index| {
        let mut file = zip.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        (name, bytes)
    }).collect()
}

fn epub(title: &str) -> Vec<u8> {
    zip(&[
        ("META-INF/container.xml".into(), br#"<container><rootfile full-path="book.opf"/></container>"#.to_vec()),
        ("book.opf".into(), format!(r#"<package><metadata><title>{title}</title><creator>Writer</creator></metadata><manifest><item id="c" href="c.xhtml"/></manifest><spine><itemref idref="c"/></spine></package>"#).into_bytes()),
        ("c.xhtml".into(), format!("<html><body><p>Words of {title}. More words. The end.</p></body></html>").into_bytes()),
    ])
}

fn at(sentence: usize, updated_at_ms: u64) -> Progress {
    serde_json::from_value(json!({ "chapterId": "c", "sentenceIndex": sentence, "sentenceText": "More words.", "updatedAtMs": updated_at_ms })).unwrap()
}

fn titles(library: &Library) -> Vec<String> { library.books().unwrap().into_iter().map(|entry| entry.title).collect() }
fn position(library: &Library, id: &str) -> Option<Progress> { library.books().unwrap().into_iter().find(|entry| entry.id == id).unwrap().progress }
fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(directory).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn the_last_good_copy_replaces_a_missing_or_damaged_index() {
    for damage in [None, Some(&b""[..]), Some(b"{\"version\":1,\"books\":["), Some(b"\0\0\0\0"), Some(b"{}")] {
        let dir = tempfile::tempdir().unwrap();
        let (index, copy) = (dir.path().join("library.json"), dir.path().join("library.json.bak"));
        let library = Library::open(dir.path()).unwrap();
        assert_eq!(library.recovery(), None);
        let id = library.import(&epub("One"), 5).unwrap().id;
        library.set_progress(&id, at(2, 10)).unwrap();
        // Damage on disk does not reach the copy, even when the app keeps saving.
        fs::write(&index, b"damaged").unwrap();
        library.set_progress(&id, at(1, 20)).unwrap();
        drop(library);
        let good = fs::read(&copy).unwrap();
        match damage { Some(bytes) => fs::write(&index, bytes).unwrap(), None => fs::remove_file(&index).unwrap() }

        let library = Library::open(dir.path()).unwrap();
        assert_eq!(library.recovery(), Some(&Recovery::LastGoodCopy));
        assert_eq!(position(&library, &id), Some(at(1, 20)));
        assert_eq!(fs::read(&copy).unwrap(), good);
        assert_eq!(fs::read(&index).unwrap(), good);
        let aside = dir.path().join("library.damaged-1.json");
        assert_eq!(fs::read(aside).ok().as_deref(), damage);
        assert_eq!(Library::open(dir.path()).unwrap().recovery(), None);
    }
}

#[test]
fn an_index_without_a_good_copy_gets_one_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let id = Library::open(dir.path()).unwrap().import(&epub("One"), 5).unwrap().id;
    let copy = dir.path().join("library.json.bak");
    for damaged in [false, true] {
        if damaged { fs::write(&copy, b"damaged").unwrap(); } else { fs::remove_file(&copy).unwrap(); }
        assert_eq!(Library::open(dir.path()).unwrap().recovery(), None);
        assert!(fs::read_to_string(&copy).unwrap().contains(&id));
    }
}

#[test]
fn the_index_is_rebuilt_from_stored_books_when_both_files_are_damaged() {
    for remove in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        let one = library.import(&epub("One"), 5).unwrap();
        library.set_progress(&one.id, at(1, 10)).unwrap();
        let parsed = library.import_parsed(&reader_epub::parse_epub(&epub("Two")).unwrap(), 6, None).unwrap();
        let lost = library.import(&epub("Three"), 7).unwrap();
        drop(library);
        fs::write(dir.path().join(format!("books/{}.epub", lost.id)), b"damaged").unwrap();
        fs::write(dir.path().join("books/.narrator-1-1.tmp"), b"unfinished").unwrap();
        for name in ["library.json", "library.json.bak"] {
            let path = dir.path().join(name);
            if remove { fs::remove_file(path).unwrap() } else { fs::write(path, name).unwrap() }
        }

        let library = Library::open(dir.path()).unwrap();
        let recovery = *library.recovery().unwrap();
        assert_eq!(recovery, Recovery::Rebuilt { books: 2, unreadable: 1 });
        assert!(recovery.message().contains("2 stored books") && recovery.message().contains("1 book could not be read"));
        let mut books = library.books().unwrap();
        books.sort_by(|a, b| a.title.cmp(&b.title));
        assert_eq!(books.iter().map(|book| (book.title.as_str(), book.author.as_str(), book.id.as_str(), book.format, book.progress.is_none())).collect::<Vec<_>>(),
            [("One", "Writer", one.id.as_str(), BookFormat::Epub, true), ("Two", "Writer", parsed.id.as_str(), BookFormat::ParsedJson, true)]);
        assert_eq!(library.read_book(&one.id).unwrap(), epub("One"));
        if !remove {
            assert_eq!(fs::read(dir.path().join("library.damaged-1.json")).unwrap(), b"library.json");
            assert_eq!(fs::read(dir.path().join("library.damaged-2.json")).unwrap(), b"library.json.bak");
        }
        // The lost book can be added again.
        library.import(&epub("Three"), 9).unwrap();
        drop(library);
        let library = Library::open(dir.path()).unwrap();
        assert_eq!((library.recovery(), library.books().unwrap().len()), (None, 3));
    }
}

#[test]
fn an_index_from_a_newer_version_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let newer = br#"{"version":2,"shelves":[]}"#;
    for name in ["library.json", "library.json.bak"] {
        fs::write(dir.path().join(name), newer).unwrap();
        assert_eq!(Library::open(dir.path()).err().unwrap(), "unsupported library version 2");
        assert_eq!(fs::read(dir.path().join(name)).unwrap(), newer);
        fs::remove_file(dir.path().join(name)).unwrap();
    }
}

/// A library with an EPUB at a saved position and a converted web book.
fn library(directory: &Path) -> (Library, String, String) {
    let library = Library::open(directory).unwrap();
    let one = library.import(&epub("One"), 5).unwrap().id;
    let book = reader_epub::parse_epub(&epub("One")).unwrap();
    let preview = ProgressPreview::for_position(&book, 0, &at(1, 100)).unwrap();
    library.set_progress_with_preview(&one, at(1, 100), Some(preview)).unwrap();
    let two = library.import_parsed(&reader_epub::parse_epub(&epub("Two")).unwrap(), 6, Some(at(2, 50))).unwrap().id;
    (library, one, two)
}

fn export(library: &Library, settings: Option<&str>) -> Vec<u8> {
    let mut bytes = Vec::new();
    library.export_backup(&mut bytes, settings).unwrap();
    bytes
}

#[test]
fn a_backup_restores_books_positions_and_settings_into_an_empty_library() {
    let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (source, one, two) = library(from.path());
    let settings = r#"{ "theme": "sepia",  "speed": 1.5 }"#;
    let bytes = export(&source, Some(settings));
    assert!(is_backup(Cursor::new(&bytes)));
    for other in [epub("One"), b"text".to_vec(), Vec::new(), bytes[..bytes.len() - 30].to_vec()] { assert!(!is_backup(Cursor::new(other))); }

    let target = Library::open(to.path()).unwrap();
    let report = target.import_backup(Cursor::new(&bytes)).unwrap();
    assert_eq!((report.added, report.already_present, report.positions_updated), (2, 0, 0));
    assert_eq!((report.settings.as_deref(), report.damaged.len()), (Some(settings), 0));
    drop(target);
    let target = Library::open(to.path()).unwrap();
    assert_eq!(target.books().unwrap(), source.books().unwrap());
    assert_eq!(target.progress_previews().unwrap(), source.progress_previews().unwrap());
    for id in [&one, &two] { assert_eq!(target.read_book(id).unwrap(), source.read_book(id).unwrap()); }
    assert_eq!(names(to.path()), ["books", "library.json", "library.json.bak"]);
    // Importing it again changes nothing.
    let again = target.import_backup(Cursor::new(&bytes)).unwrap();
    assert_eq!((again.added, again.already_present, again.positions_updated), (0, 2, 0));
    assert_eq!(target.books().unwrap(), source.books().unwrap());
    assert_eq!(target.import_backup(Cursor::new(export(&source, None))).unwrap().settings, None);
    assert!(source.export_backup(Vec::new(), Some("not json")).is_err());
}

#[test]
fn a_merge_keeps_the_newer_position_and_does_not_duplicate_books() {
    let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (source, one, two) = library(from.path());
    let bytes = export(&source, None);
    let target = Library::open(to.path()).unwrap();
    target.import(&epub("Mine"), 1).unwrap();
    target.import(&epub("One"), 2).unwrap();
    target.import_parsed(&reader_epub::parse_epub(&epub("Two")).unwrap(), 3, Some(at(0, 51))).unwrap();
    // The file of a listed book is put back as well.
    fs::remove_file(to.path().join(format!("books/{one}.epub"))).unwrap();
    let report = target.import_backup(Cursor::new(bytes)).unwrap();
    assert_eq!((report.added, report.already_present, report.positions_updated), (0, 2, 1));
    assert_eq!(titles(&target), ["Mine", "One", "Two"]);
    assert_eq!(position(&target, &one), Some(at(1, 100)));
    assert_eq!(position(&target, &two), Some(at(0, 51)));
    assert!(target.progress_previews().unwrap()[&one].matches(&at(1, 100)));
    assert_eq!(target.books().unwrap()[1].added_at_ms, 2);
    assert_eq!(target.read_book(&one).unwrap(), epub("One"));
}

#[test]
fn an_export_leaves_out_damaged_books_and_reports_full_storage() {
    let dir = tempfile::tempdir().unwrap();
    let (library, one, two) = library(dir.path());
    fs::write(dir.path().join(format!("books/{one}.epub")), b"damaged").unwrap();
    let mut bytes = Vec::new();
    let report = library.export_backup(&mut bytes, None).unwrap();
    assert_eq!((report.books, report.skipped), (1, vec!["One".to_string()]));
    assert_eq!(unzip(&bytes).iter().map(|(name, _)| name.clone()).collect::<Vec<_>>(), [format!("books/{two}.json"), "narrator-backup.json".into()]);

    struct Full(usize);
    impl Write for Full {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| io::Error::from_raw_os_error(28))?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> { Ok(()) }
    }
    for space in [0, 100, 600] {
        assert_eq!(Problem::of(&library.export_backup(Full(space), None).unwrap_err()), Problem::StorageFull);
    }
}

/// Change the files of a good backup, then import it into a library with one book.
fn tampered(change: impl FnOnce(&mut Vec<(String, Vec<u8>)>, &str, &str)) -> (Result<reader_library::RestoreReport, String>, Vec<String>) {
    let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (source, one, two) = library(from.path());
    let mut files = unzip(&export(&source, Some("{}")));
    change(&mut files, &one, &two);
    let target = Library::open(to.path()).unwrap();
    target.import(&epub("Mine"), 1).unwrap();
    let result = target.import_backup(Cursor::new(zip(&files)));
    let titles = titles(&target);
    assert_eq!(names(to.path()), ["books", "library.json", "library.json.bak"]);
    assert_eq!(names(&to.path().join("books")).len(), titles.len());
    drop(target);
    assert_eq!(self::titles(&Library::open(to.path()).unwrap()), titles);
    (result, titles)
}

fn manifest(files: &mut [(String, Vec<u8>)], change: impl FnOnce(&mut Value)) {
    let (_, bytes) = files.iter_mut().find(|(name, _)| name == "narrator-backup.json").unwrap();
    let mut value = serde_json::from_slice(bytes).unwrap();
    change(&mut value);
    *bytes = serde_json::to_vec(&value).unwrap();
}

#[test]
fn a_damaged_book_in_a_backup_does_not_stop_the_others() {
    let (result, titles) = tampered(|files, _, _| files[0].1[60] ^= 1);
    let report = result.unwrap();
    assert_eq!((report.added, report.damaged), (1, vec!["One".to_string()]));
    assert_eq!(titles, ["Mine", "Two"]);
    let (result, titles) = tampered(|files, one, _| files.retain(|(name, _)| !name.contains(one) && name != "settings.json"));
    assert_eq!((result.unwrap().damaged, titles.len()), (vec!["One".to_string()], 2));
    let (result, _) = tampered(|files, _, _| files.iter_mut().find(|(name, _)| name == "settings.json").unwrap().1 = b"{".to_vec());
    assert_eq!(result.map(|report| (report.damaged, report.settings, report.added)), Ok((vec!["Settings".to_string()], None, 2)));
}

#[test]
fn a_book_that_matches_its_hash_must_still_be_a_usable_book() {
    use sha2::{Digest, Sha256};
    let mut book = serde_json::to_value(reader_epub::parse_epub(&epub("Two")).unwrap()).unwrap();
    book["chapters"][0]["sentences"][0]["formatting"] = json!([{ "startIndex": 1, "endIndex": 9999, "type": "bold" }]);
    for (format, content) in [("json", serde_json::to_vec(&book).unwrap()), ("json", b"{}".to_vec()), ("epub", b"not a book".to_vec())] {
        let (result, titles) = tampered(|files, _, two| {
            let id = format!("{:x}", Sha256::digest(&content));
            manifest(files, |value| {
                value["books"][1]["id"] = id.as_str().into();
                value["books"][1]["format"] = if format == "json" { "parsed-json" } else { "epub" }.into();
            });
            let file = files.iter_mut().find(|(name, _)| name.contains(two)).unwrap();
            *file = (format!("books/{id}.{format}"), content);
        });
        assert_eq!((result.unwrap().damaged, titles), (vec!["Two".to_string()], vec!["Mine".to_string(), "One".into()]));
    }
}

#[test]
fn an_invalid_backup_is_refused_and_changes_nothing() {
    type Change = fn(&mut Vec<(String, Vec<u8>)>, &str, &str);
    let cases: [(Change, Problem); 9] = [
        (|files, _, _| manifest(files, |value| { *value = json!({ "format": "narrator-library-backup", "version": 2 }); }), Problem::BackupTooNew),
        (|files, _, _| manifest(files, |value| value["version"] = 0.into()), Problem::BackupDamaged),
        (|files, _, _| manifest(files, |value| value["format"] = "other".into()), Problem::BackupDamaged),
        (|files, _, _| manifest(files, |value| value["books"][0]["id"] = "../../outside".into()), Problem::BackupDamaged),
        (|files, _, _| manifest(files, |value| value["books"][1] = value["books"][0].clone()), Problem::BackupDamaged),
        (|files, _, _| files.retain(|(name, _)| name != "narrator-backup.json"), Problem::BackupDamaged),
        (|files, _, _| files.retain(|(name, _)| !name.starts_with("books/")), Problem::BackupDamaged),
        (|files, _, _| files.iter_mut().find(|(name, _)| name == "settings.json").unwrap().1 = vec![b' '; 1024 * 1024 + 1], Problem::TooLarge),
        (|files, _, _| files.iter_mut().find(|(name, _)| name == "narrator-backup.json").unwrap().1 = vec![b' '; 32 * 1024 * 1024 + 1], Problem::TooLarge),
    ];
    for (index, (change, problem)) in cases.into_iter().enumerate() {
        let (result, titles) = tampered(change);
        let error = result.unwrap_err();
        assert_eq!((Problem::of(&error), titles), (problem, vec!["Mine".to_string()]), "case {index}: {error}");
    }
    let dir = tempfile::tempdir().unwrap();
    let error = Library::open(dir.path()).unwrap().import_backup(Cursor::new(b"text")).unwrap_err();
    assert_eq!(Problem::of(&error), Problem::BackupDamaged);
}

#[test]
fn a_restore_that_cannot_be_saved_is_undone() {
    let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let bytes = export(&library(from.path()).0, None);
    let target = Library::open(to.path()).unwrap();
    fs::create_dir(to.path().join("library.json")).unwrap(); // atomic rename over a directory fails
    assert!(target.import_backup(Cursor::new(bytes)).is_err());
    assert!(target.books().unwrap().is_empty());
    assert!(names(&to.path().join("books")).is_empty());
}
