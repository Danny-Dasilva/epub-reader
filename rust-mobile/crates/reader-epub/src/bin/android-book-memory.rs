//! Host observation of the Android session's post-parse markup release.
#[path = "../../../../apps/android/src/book_memory.rs"]
mod book_memory;
use std::{env, fs, hint::black_box};

fn rss_kib() -> Option<u64> {
    fs::read_to_string("/proc/self/status").ok()?.lines()
        .find(|line| line.starts_with("VmRSS:"))?.split_whitespace().nth(1)?.parse().ok()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args().nth(1).ok_or("usage: android-book-memory FILE.epub")?;
    let bytes = fs::read(&path)?;
    let mut book = reader_epub::parse_epub(&bytes)?;
    drop(bytes);
    let before = rss_kib();
    let markup_bytes: usize = book.chapters.iter().map(|c| c.content.len()).sum();
    let markup_capacity: usize = book.chapters.iter().map(|c| c.content.capacity()).sum();
    let sentences: usize = book.chapters.iter().map(|c| c.sentences.len()).sum();
    book_memory::release_chapter_markup(&mut book);
    let after = rss_kib();
    black_box(&book);
    println!("{}", serde_json::json!({"chapters":book.chapters.len(),"sentences":sentences,
        "markup_bytes_released":markup_bytes,"markup_capacity_released":markup_capacity,
        "rss_before_kib":before,"rss_after_kib":after}));
    Ok(())
}
