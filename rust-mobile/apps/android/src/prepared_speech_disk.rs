//! Bounded, disposable copies of completed speech. The live cache and the
//! audio output never depend on a successful disk write.
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    marker::PhantomData,
    path::{Path, PathBuf},
};

use std::{collections::{HashSet, VecDeque}, ffi::OsString, sync::Mutex, time::SystemTime};

#[cfg(target_os = "android")]
use std::sync::MutexGuard;

/// About an hour and a half of speech.
const MAX_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ENTRY: u64 = 2 * 1024 * 1024;
pub(super) const MAX_ENTRIES: usize = 4096;
const MAX_METADATA: usize = 128 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Warning {
    IncompleteModelTiming,
    UnsupportedTranscript,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Word {
    pub start: u64,
    pub end: u64,
    pub source: std::ops::Range<usize>,
    pub aligned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Metadata {
    pub rate: u32,
    pub words: Vec<Word>,
    pub warning: Option<Warning>,
}

pub struct Sentence<M = Metadata> {
    pub pcm: Vec<f32>,
    pub metadata: M,
}

/// What the directory holds, oldest first, so that saving a sentence does not
/// examine every earlier one. Any other change to the directory moves its
/// modification time, and the list is then read again.
struct Listing {
    directory: PathBuf,
    stamp: Option<SystemTime>,
    entries: VecDeque<(PathBuf, u64)>,
    used: u64,
}

static LISTING: Mutex<Option<Listing>> = Mutex::new(None);

impl Listing {
    fn read(directory: &Path) -> io::Result<Self> {
        let stamp = modified(directory);
        let mut found = Vec::new();
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            if !speech_file(&entry) { continue; }
            // Android can clear the cache at any time.
            let Ok(metadata) = entry.metadata() else { continue; };
            found.push((metadata.modified().ok(), entry.path(), metadata.len()));
        }
        found.sort_unstable();
        Ok(Self { directory: directory.into(), stamp, used: found.iter().map(|entry| entry.2).sum(),
            entries: found.into_iter().map(|(_, path, len)| (path, len)).collect() })
    }

    fn remove(&mut self, path: &Path) {
        if let Some(at) = self.entries.iter().position(|entry| entry.0 == path) {
            self.used -= self.entries.remove(at).map_or(0, |entry| entry.1);
        }
    }
}

fn modified(directory: &Path) -> Option<SystemTime> { fs::metadata(directory).ok()?.modified().ok() }

#[derive(Clone)]
pub struct Store<M = Metadata> {
    directory: PathBuf,
    budget: u64,
    format: PhantomData<fn() -> M>,
}

pub fn valid_book_id(book: &str) -> bool {
    book.len() == 64 && book.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl<M: DeserializeOwned + Serialize> Store<M> {
    pub fn new(cache: &Path, available: usize) -> Self {
        Self { directory: cache.join("prepared-speech-v2"), budget: MAX_BYTES.min(available as u64 / 2), format: PhantomData }
    }

    fn path(&self, book: &str, key: &[u8; 32]) -> Option<PathBuf> {
        if !valid_book_id(book) { return None; }
        let hash = key.iter().fold(String::with_capacity(64), |mut out, byte| {
            use std::fmt::Write;
            let _ = write!(out, "{byte:02x}");
            out
        });
        Some(self.directory.join(format!("{book}-{hash}.pcm")))
    }

    pub fn directory_stamp(&self) -> Option<SystemTime> { modified(&self.directory) }

    /// Which of a book's records are saved. One listing serves them all.
    pub fn saved(&self, book: &str) -> impl Fn(&[u8; 32]) -> bool + use<'_, M> {
        let names: HashSet<OsString> = fs::read_dir(&self.directory).into_iter().flatten().flatten()
            .map(|entry| entry.file_name()).filter(|name| name.to_str().is_some_and(|name| name.starts_with(book))).collect();
        let book = book.to_owned();
        move |key| self.path(&book, key).is_some_and(|path| path.file_name().is_some_and(|name| names.contains(name)))
    }

    pub fn read(&self, book: &str, key: &[u8; 32]) -> Option<Sentence<M>> {
        let mut bytes = Vec::new();
        File::open(self.path(book, key)?).ok()?.take(MAX_ENTRY + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > MAX_ENTRY { return None; }
        let (checksum, payload) = bytes.split_at_checked(32)?;
        let mut hash = Sha256::new();
        hash.update(key);
        hash.update(payload);
        if checksum != &hash.finalize()[..] { return None; }
        let (length, payload) = payload.split_at_checked(4)?;
        let length = u32::from_le_bytes(length.try_into().ok()?) as usize;
        if length > MAX_METADATA { return None; }
        let (metadata, pcm) = payload.split_at_checked(length)?;
        if pcm.is_empty() || pcm.len() % 2 != 0 { return None; }
        Some(Sentence {
            metadata: serde_json::from_slice(metadata).ok()?,
            pcm: pcm.chunks_exact(2).map(|sample| f32::from(i16::from_le_bytes([sample[0], sample[1]])) / 32_768.).collect(),
        })
    }

    /// The caller rechecks library membership under the same writer lock
    /// used by removal. Report true only after publishing a complete record.
    pub fn write(&self, book: &str, key: &[u8; 32], sentence: Sentence<M>, keep: impl FnOnce() -> bool) -> io::Result<bool> {
        self.write_record(book, key, sentence, true, keep)
    }

    /// Earlier chapter preparation may use spare space without displacing
    /// records already saved for playback.
    pub fn write_without_eviction(&self, book: &str, key: &[u8; 32], sentence: Sentence<M>,
        keep: impl FnOnce() -> bool) -> io::Result<bool> {
        self.write_record(book, key, sentence, false, keep)
    }

    fn write_record(&self, book: &str, key: &[u8; 32], sentence: Sentence<M>, evict: bool,
        keep: impl FnOnce() -> bool) -> io::Result<bool> {
        let Some(path) = self.path(book, key) else { return Ok(false); };
        let metadata = serde_json::to_vec(&sentence.metadata).map_err(io::Error::other)?;
        if metadata.len() > MAX_METADATA || sentence.pcm.is_empty() { return Ok(false); }
        let Some(pcm_bytes) = sentence.pcm.len().checked_mul(2) else { return Ok(false); };
        let bytes = (36 + metadata.len()) as u64 + pcm_bytes as u64;
        if bytes > MAX_ENTRY || bytes > self.budget { return Ok(false); }
        let mut payload = Vec::with_capacity(bytes as usize - 32);
        payload.extend_from_slice(&(metadata.len() as u32).to_le_bytes());
        payload.extend_from_slice(&metadata);
        // Sixteen bits are as many as the voices need, in half the space.
        for sample in sentence.pcm { payload.extend_from_slice(&((sample * 32_768.).round() as i16).to_le_bytes()); }
        let mut hash = Sha256::new();
        hash.update(key);
        hash.update(&payload);

        fs::create_dir_all(&self.directory)?;
        let _writer = self.lock_writer()?;
        if !keep() { return Ok(false); }
        let mut listing = LISTING.lock().map_err(|_| io::Error::other("prepared speech list poisoned"))?;
        let stamp = self.directory_stamp();
        let mut saved = match listing.take().filter(|saved| stamp.is_some() && saved.directory == self.directory && saved.stamp == stamp) {
            Some(saved) => saved,
            None => {
                // Speech saved by an earlier version cannot be read any more.
                let _ = fs::remove_dir_all(self.directory.with_file_name("prepared-speech-v1"));
                Listing::read(&self.directory)?
            }
        };
        let replaced = saved.entries.iter().find(|entry| entry.0 == path).map(|entry| entry.1);
        if !evict && (saved.used - replaced.unwrap_or(0) > self.budget - bytes
            || saved.entries.len() - usize::from(replaced.is_some()) >= MAX_ENTRIES) {
            *listing = Some(saved);
            return Ok(false);
        }
        saved.remove(&path);
        while saved.used > self.budget - bytes || saved.entries.len() >= MAX_ENTRIES {
            let Some((old, len)) = saved.entries.pop_front() else { break; };
            match fs::remove_file(old) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => saved.used -= len,
            }
        }
        let pending = self.directory.join("pending.tmp");
        let result = (|| -> io::Result<()> {
            let mut file = File::create(&pending)?;
            file.write_all(&hash.finalize())?;
            file.write_all(&payload)?;
            drop(file);
            fs::rename(&pending, &path)
        })();
        if result.is_err() { let _ = fs::remove_file(pending); } else {
            saved.entries.push_back((path, bytes));
            saved.used += bytes;
            saved.stamp = self.directory_stamp();
            *listing = Some(saved);
        }
        result.map(|()| true)
    }

    pub fn remove_book(&self, book: &str) {
        if !valid_book_id(book) { return; }
        let Ok(_writer) = self.lock_writer() else { return; };
        if let Ok(mut listing) = LISTING.lock() { *listing = None; }
        let _ = fs::remove_file(self.directory.join("pending.tmp"));
        let Ok(entries) = fs::read_dir(&self.directory) else { return; };
        let prefix = format!("{book}-");
        for entry in entries.flatten().filter(speech_file) {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    #[cfg(target_os = "android")]
    fn lock_writer(&self) -> io::Result<MutexGuard<'static, ()>> {
        // Android's reader and its preparation worker share one app process.
        static WRITER: Mutex<()> = Mutex::new(());
        WRITER.lock().map_err(|_| io::Error::other("prepared speech lock poisoned"))
    }

    #[cfg(not(target_os = "android"))]
    fn lock_writer(&self) -> io::Result<File> {
        // Multiple desktop processes can open the same library. Serialize
        // pruning and atomic writes across processes without locking reads.
        let file = File::options().read(true).write(true).create(true).truncate(false)
            .open(self.directory.join(".lock"))?;
        file.lock()?;
        Ok(file)
    }
}

fn speech_file(entry: &fs::DirEntry) -> bool {
    entry.file_type().is_ok_and(|kind| kind.is_file()) && entry.path().extension().is_some_and(|ext| ext == "pcm")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!("narrator-disk-speech-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    fn timed() -> Sentence {
        Sentence { pcm: vec![0.13, -0.2, -0.0, 0.9], metadata: Metadata { rate: 24_000, words: vec![Word {
            start: 0, end: 3, source: 9..15, aligned: false,
        }], warning: Some(Warning::IncompleteModelTiming) } }
    }

    #[test]
    fn new_store_reads_the_same_pcm_and_words_and_rejects_corruption() {
        let dir = Fixture::new();
        let book = "a".repeat(64);
        let key = [7; 32];
        let original = Store::new(&dir.0, 64 * 1024);
        assert!(original.write(&book, &key, timed(), || true).unwrap());
        let reopened: Store = Store::new(&dir.0, 64 * 1024);
        let restored = reopened.read(&book, &key).unwrap();
        assert_eq!(restored.metadata, timed().metadata);
        assert_eq!(restored.pcm.len(), timed().pcm.len());
        assert!(restored.pcm.iter().zip(timed().pcm).all(|(saved, sample)| (saved - sample).abs() <= 0.5 / 32_768.));
        assert!(reopened.read(&book, &[8; 32]).is_none());
        let path = reopened.path(&book, &key).unwrap();
        let mut bytes = fs::read(&path).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(path, bytes).unwrap();
        assert!(reopened.read(&book, &key).is_none());
    }

    #[test]
    fn bounds_storage_and_removes_only_the_selected_books_audio() {
        let dir = Fixture::new();
        let book = "a".repeat(64);
        let other = "b".repeat(64);
        let store = Store::new(&dir.0, 720);
        for n in 0..5 { store.write(&book, &[n; 32], timed(), || true).unwrap(); }
        let disk_used: u64 = fs::read_dir(&store.directory).unwrap()
            .map(|entry| entry.unwrap().metadata().unwrap().len()).sum();
        assert!(disk_used <= 360);
        assert!(store.read(&book, &[0; 32]).is_none());
        assert!(store.read(&book, &[4; 32]).is_some());
        store.write(&other, &[5; 32], timed(), || true).unwrap();
        store.remove_book(&book);
        assert!(!store.write(&book, &[6; 32], timed(), || false).unwrap());
        assert!(store.read(&book, &[4; 32]).is_none());
        assert!(store.read(&book, &[6; 32]).is_none());
        assert!(store.read(&other, &[5; 32]).is_some());
    }

    #[test]
    fn a_full_store_drops_the_oldest_and_notices_a_cache_cleared_by_the_system() {
        let dir = Fixture::new();
        let book = "a".repeat(64);
        let old = dir.0.join("prepared-speech-v1");
        fs::create_dir(&old).unwrap();
        fs::write(old.join("stale.pcm"), [0; 64]).unwrap();
        let store: Store = Store::new(&dir.0, 2_000);
        for n in 0..40 { assert!(store.write(&book, &[n; 32], timed(), || true).unwrap()); }
        assert!(!old.exists());
        let kept = |store: &Store| { let saved = store.saved(&book); (0..=60).filter(|n| saved(&[*n; 32])).collect::<Vec<u8>>() };
        let before = kept(&store);
        assert_eq!(before, (40 - before.len() as u8..40).collect::<Vec<_>>());
        assert!(before.len() > 2);
        let size = fs::metadata(store.path(&book, &[39; 32]).unwrap()).unwrap().len();
        assert_eq!(before.len() as u64, 1_000 / size);
        // Saving a sentence again replaces it without dropping another.
        assert!(store.write_without_eviction(&book, &[39; 32], timed(), || true).unwrap());
        assert_eq!(kept(&store), before);
        fs::remove_dir_all(&store.directory).unwrap();
        for n in 50..52 { assert!(store.write(&book, &[n; 32], timed(), || true).unwrap()); }
        assert_eq!(kept(&store), [50, 51]);
    }

    #[test]
    fn earlier_audio_fills_spare_space_without_displacing_saved_audio() {
        let dir = Fixture::new();
        let book = "a".repeat(64);
        let store = Store::new(&dir.0, 720);
        assert!(store.write(&book, &[1; 32], timed(), || true).unwrap());
        assert!(store.write_without_eviction(&book, &[2; 32], timed(), || true).unwrap());
        assert!(!store.write_without_eviction(&book, &[3; 32], timed(), || true).unwrap());
        assert!(store.read(&book, &[1; 32]).is_some());
        assert!(store.read(&book, &[2; 32]).is_some());
        assert!(store.read(&book, &[3; 32]).is_none());
    }
}
