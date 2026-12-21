//! Reader state and commands shared by the platform media controls.
use reader_epub::Book;
use reader_library::Library;
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Session;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::Session;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{window_id, Session};

// The reader's existing 15-second transport action moves four sentences.
pub const SENTENCE_US: i64 = 15_000_000 / 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    Stopped,
    Paused,
    Playing,
}

#[derive(Clone)]
pub struct View {
    pub book: Arc<Book>,
    pub chapter: usize,
    pub position_us: i64,
    pub length_us: i64,
    pub playback: Playback,
    pub speed: u32,
    pub volume: u32,
    pub previous: bool,
    pub next: bool,
}

impl View {
    fn title(&self) -> &str {
        let chapter = &self.book.chapters[self.chapter].title;
        if chapter.trim().is_empty() {
            self.book.title.as_str()
        } else {
            chapter.as_str()
        }
    }

    fn same_track(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.book, &other.book) && self.chapter == other.chapter
    }
}

pub fn track_id(book: &Book, chapter: usize) -> String {
    let book_key = Sha256::digest(book.id.as_bytes());
    format!("/org/mpris/MediaPlayer2/Track/b{book_key:x}/c{chapter}")
}

pub fn sentence_step(offset_us: i64) -> isize {
    (offset_us as f64 / SENTENCE_US as f64).round() as isize
}

pub enum Action {
    Play,
    Pause,
    PlayPause,
    Stop,
    Adjacent(bool),
    Seek(i64),
    SetPosition(String, i64),
    SetRate(u32),
    SetVolume(u32),
}

pub struct Command {
    pub book: Arc<Book>,
    pub action: Action,
    pub applied: Option<flume::Sender<bool>>,
}

fn rate_preset(rate: f64) -> Option<u32> {
    if !rate.is_finite() || !(0.5..=2.0).contains(&rate) {
        return None;
    }
    let percent = (rate * 100.0).round() as u32;
    crate::playback_speed::PRESETS
        .into_iter()
        .min_by_key(|speed| speed.abs_diff(percent))
}

fn cover_thumbnail(library: &Library, id: &str, book: &Book) -> Option<Vec<u8>> {
    // The library validates the identifier before looking up the cover. Use
    // the same bounded thumbnail cache as the bookshelf.
    if let Some(cover) = library.read_cover_thumbnail(id).ok()? {
        return Some(cover);
    }
    let cover = crate::library_cover::thumbnail(book.cover.as_deref()?)?;
    library.store_cover_thumbnail(id, &cover).ok()?;
    Some(cover)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_seek_matches_reader_skips_and_handles_extreme_offsets() {
        assert_eq!(sentence_step(15_000_000), 4);
        assert_eq!(sentence_step(-15_000_000), -4);
        assert_eq!(sentence_step(0), 0);
        assert!(sentence_step(i64::MAX) > 4);
        assert!(sentence_step(i64::MIN) < -4);
    }
}
