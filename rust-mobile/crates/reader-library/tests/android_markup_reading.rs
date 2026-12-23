//! Android drops the in-memory raw markup only after structured import.
//! Exercise actual reading consumers and reopen from the persisted source.
#[path = "../../../apps/android/src/book_memory.rs"]
mod book_memory;
#[path = "../../../apps/android/src/reading_layout.rs"]
mod reading_layout;

use reader_epub::{speech_cursor::SpeechCursor, Book};
use reader_library::{resolve_sentence_progress, BookFormat, Library};
use reader_search::SearchIndex;
use serde_json::{json, Value};

const EPUB: &[u8] = include_bytes!("../../../../e2e/fixtures/sample-image.epub");

fn reading_snapshot(book: &Book, query: &str) -> Value {
    let rows: Vec<_> = book.chapters.iter().map(|chapter| {
        reading_layout::rows(chapter).iter().map(|row| match row {
            reading_layout::Row::Text { text, global_start, formatting, kind, level, indent } => json!({
                "text": text, "indent": indent, "global_start": global_start, "kind": kind, "level": level,
                "formatting": formatting.iter().map(|span| json!({"start": span.range.start, "end": span.range.end, "kind": span.kind})).collect::<Vec<_>>(),
            }),
            reading_layout::Row::Image(image) => json!({ "image": image.src, "alt": image.alt, "at": image.sentence_index }),
        }).collect::<Vec<_>>()
    }).collect();
    let hits = SearchIndex::new(book)
        .search(query, 100)
        .iter()
        .map(|hit| {
            json!({
                "chapter": hit.chapter_index, "sentence": hit.sentence_index, "id": hit.sentence_id,
                "start": hit.bytes.start, "end": hit.bytes.end,
            })
        })
        .collect::<Vec<_>>();
    let speech = SpeechCursor::new(book, 0, 0).map(|item| json!({
        "text": item.text, "chapter": item.chapter, "sentence": item.sentence, "offset": item.source_offset,
    })).collect::<Vec<_>>();
    let navigation: Vec<_> = book.chapters.iter().map(|chapter| {
        let rows = reading_layout::rows(chapter);
        json!({
            "sentence_rows": reading_layout::sentence_rows(chapter, &rows),
            "targets": (0..chapter.sentences.len()).map(|i| reading_layout::target_offset(chapter, i)).collect::<Vec<_>>(),
            "initial_row": reading_layout::initial_row_at_start(0, rows.len()),
        })
    }).collect();
    json!({ "rows": rows, "hits": hits, "speech": speech, "navigation": navigation })
}

#[test]
fn image_epub_keeps_reading_search_and_narration_after_markup_release() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path()).unwrap();
    let (entry, mut book) = library.import_with_book(EPUB, 1).unwrap();
    assert!(book
        .chapters
        .iter()
        .any(|chapter| !chapter.content.is_empty()));
    assert!(book
        .chapters
        .iter()
        .any(|chapter| !chapter.images.is_empty()));
    let image = book
        .chapters
        .iter()
        .flat_map(|chapter| &chapter.images)
        .next()
        .unwrap();
    assert_eq!(image.alt, "A red square");
    assert!(image.src.starts_with("data:image/png;base64,iVBORw0KGgo"));
    let before = reading_snapshot(&book, "image");
    assert!(!before["hits"].as_array().unwrap().is_empty());
    assert!(before["rows"].as_array().unwrap().iter().any(|rows| rows
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row.get("image").is_some())));
    book_memory::release_chapter_markup(&mut book);
    assert!(book
        .chapters
        .iter()
        .all(|chapter| chapter.content.is_empty()));
    assert_eq!(reading_snapshot(&book, "image"), before);
    assert_eq!(library.read_book(&entry.id).unwrap(), EPUB);
    drop(library);
    let reopened = Library::open(temp.path()).unwrap();
    let source = reopened.read_book(&entry.id).unwrap();
    let reparsed = reader_epub::parse_epub(&source).unwrap();
    assert!(reparsed
        .chapters
        .iter()
        .any(|chapter| !chapter.content.is_empty()));
    assert_eq!(reading_snapshot(&reparsed, "image"), before);
}

#[test]
fn legacy_backup_keeps_formatting_images_progress_and_persisted_markup() {
    let backup = json!({
        "format":"narrator-web-library", "version":1,
        "books":[{"id":"legacy-book", "title":"Sample", "author":"Author", "chapters":[{
            "id":"legacy-chapter", "title":"Intro 🐈", "href":"c.xhtml",
            "content":"<p>A 🐈 <b>bold</b>.</p>", "plainText":"A 🐈 bold. A last sentence.",
            "sentences":[
                {"id":"s0", "text":"Intro 🐈."},
                {"id":"s1", "text":"A 🐈 bold.", "blockType":"paragraph", "isBlockStart":true,
                 "formatting":[{"startIndex":5, "endIndex":9, "type":"bold"}]},
                {"id":"s2", "text":"A last sentence.", "blockType":"paragraph", "isBlockEnd":true}
            ],
            "images":[{"id":"image-1", "src":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAIAAAAmkwkpAAAAEElEQVR4nGP4z8AARwzEcQCukw/x0F8jngAAAABJRU5ErkJggg==", "alt":"🖼️", "sentenceIndex":2}]
        }]}],
        "progress":{"legacy-book":{"chapterIndex":0, "sentenceIndex":1, "lastReadAt":3}}
    });
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path()).unwrap();
    assert_eq!(
        library
            .import_web_backup(&serde_json::to_vec(&backup).unwrap())
            .unwrap()
            .added,
        1
    );
    let entry = library.books().unwrap().pop().unwrap();
    assert_eq!(entry.format, BookFormat::ParsedJson);
    let preview = library.progress_previews().unwrap()[&entry.id].clone();
    assert!(preview.matches(entry.progress.as_ref().unwrap()));
    assert_eq!(preview.book_percent, Some(33));
    assert_eq!(Library::open(temp.path()).unwrap().progress_previews().unwrap()[&entry.id], preview);
    let stored = library.read_book(&entry.id).unwrap();
    std::fs::remove_file(temp.path().join("books").join(format!("{}.json", entry.id))).unwrap();
    let duplicate = library.import_web_backup(&serde_json::to_vec(&backup).unwrap()).unwrap();
    assert_eq!(duplicate.already_present, 1);
    assert_eq!(library.read_book(&entry.id).unwrap(), stored);
    assert_eq!(library.books().unwrap()[0].progress, entry.progress);
    // A failed duplicate repair after an earlier new book was staged must
    // leave the in-memory index unchanged as well as the on-disk index.
    let stored_path = temp.path().join("books").join(format!("{}.json", entry.id));
    std::fs::remove_file(&stored_path).unwrap();
    std::fs::create_dir(&stored_path).unwrap();
    let mut mixed = backup.clone();
    let mut new_book = mixed["books"][0].clone();
    new_book["id"] = json!("another-legacy-book");
    mixed["books"].as_array_mut().unwrap().insert(0, new_book);
    mixed["progress"]["another-legacy-book"] = json!({"chapterIndex":0, "sentenceIndex":2, "lastReadAt":4});
    assert!(library.import_web_backup(&serde_json::to_vec(&mixed).unwrap()).is_err());
    assert_eq!(library.books().unwrap(), vec![entry.clone()]);
    assert_eq!(library.progress_previews().unwrap().len(), 1);
    assert_eq!(library.progress_previews().unwrap()[&entry.id], preview);
    assert_eq!(Library::open(temp.path()).unwrap().books().unwrap(), vec![entry.clone()]);
    std::fs::remove_dir(&stored_path).unwrap();
    library.import_web_backup(&serde_json::to_vec(&backup).unwrap()).unwrap();
    let mut book: Book = serde_json::from_slice(&stored).unwrap();
    assert_eq!(book.chapters[0].content, "<p>A 🐈 <b>bold</b>.</p>");
    let before = reading_snapshot(&book, "bold");
    assert!(!before["hits"].as_array().unwrap().is_empty());
    assert_eq!(
        resolve_sentence_progress(&book.chapters[0], entry.progress.as_ref().unwrap()),
        1
    );
    let bold = &book.chapters[0].sentences[1].formatting[0];
    assert_eq!(
        &book.chapters[0].sentences[1].text[bold.start_index..bold.end_index],
        "bold"
    );
    book_memory::release_chapter_markup(&mut book);
    assert_eq!(reading_snapshot(&book, "bold"), before);
    assert_eq!(
        resolve_sentence_progress(&book.chapters[0], entry.progress.as_ref().unwrap()),
        1
    );
    assert_eq!(library.read_book(&entry.id).unwrap(), stored);
    drop(library);
    let reopened = Library::open(temp.path()).unwrap();
    let restored: Book = serde_json::from_slice(&reopened.read_book(&entry.id).unwrap()).unwrap();
    assert_eq!(restored.chapters[0].content, "<p>A 🐈 <b>bold</b>.</p>");
    assert_eq!(reading_snapshot(&restored, "bold"), before);
}
