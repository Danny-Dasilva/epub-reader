//! Reduce the Android reading session's retained book memory.
//!
//! The reader renders parsed sentences, formatting and extracted images; the
//! original chapter XHTML is not used during a reading session. The library
//! still stores the original EPUB or imported backup separately on disk.
pub fn release_chapter_markup(book: &mut reader_epub::Book) {
    for chapter in &mut book.chapters {
        chapter.content = String::new();
    }
}
