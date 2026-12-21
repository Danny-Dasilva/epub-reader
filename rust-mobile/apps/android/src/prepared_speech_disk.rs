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

#[cfg(target_os = "android")]
use std::sync::{Mutex, MutexGuard};

const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_ENTRY: u64 = 2 * 1024 * 1024;
pub(super) const MAX_ENTRIES: usize = 256;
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
        Self { directory: cache.join("prepared-speech-v1"), budget: MAX_BYTES.min(available as u64 / 2), format: PhantomData }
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

    pub fn directory_stamp(&self) -> Option<std::time::SystemTime> {
        fs::metadata(&self.directory).ok()?.modified().ok()
    }

    pub fn has_record(&self, book: &str, key: &[u8; 32]) -> bool {
        self.path(book, key).and_then(|path| fs::metadata(path).ok())
            .is_some_and(|metadata| metadata.is_file() && (40..=MAX_ENTRY).contains(&metadata.len()))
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
        if pcm.is_empty() || pcm.len() % 4 != 0 { return None; }
        Some(Sentence {
            metadata: serde_json::from_slice(metadata).ok()?,
            pcm: pcm.chunks_exact(4).map(|sample| f32::from_le_bytes(sample.try_into().unwrap())).collect(),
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
        let Some(pcm_bytes) = sentence.pcm.len().checked_mul(4) else { return Ok(false); };
        let bytes = (36 + metadata.len()) as u64 + pcm_bytes as u64;
        if bytes > MAX_ENTRY || bytes > self.budget { return Ok(false); }
        let mut payload = Vec::with_capacity(bytes as usize - 32);
        payload.extend_from_slice(&(metadata.len() as u32).to_le_bytes());
        payload.extend_from_slice(&metadata);
        for sample in sentence.pcm { payload.extend_from_slice(&sample.to_le_bytes()); }
        let mut hash = Sha256::new();
        hash.update(key);
        hash.update(&payload);

        fs::create_dir_all(&self.directory)?;
        let _writer = self.lock_writer()?;
        if !keep() { return Ok(false); }
        let mut entries = Vec::new();
        let mut used = 0u64;
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            if entry.path() == path || !speech_file(&entry) { continue; }
            let metadata = entry.metadata()?;
            used = used.saturating_add(metadata.len());
            entries.push((metadata.modified().ok(), metadata.len(), entry.path()));
        }
        let mut count = entries.len();
        if used > self.budget - bytes || count >= MAX_ENTRIES {
            if !evict { return Ok(false); }
            entries.sort_unstable();
            for (_, len, old) in entries {
                if used <= self.budget - bytes && count < MAX_ENTRIES { break; }
                fs::remove_file(old)?;
                used = used.saturating_sub(len);
                count -= 1;
            }
        }
        let pending = self.directory.join("pending.tmp");
        let result = (|| -> io::Result<()> {
            let mut file = File::create(&pending)?;
            file.write_all(&hash.finalize())?;
            file.write_all(&payload)?;
            drop(file);
            fs::rename(&pending, path)
        })();
        if result.is_err() { let _ = fs::remove_file(pending); }
        result.map(|()| true)
    }

    pub fn remove_book(&self, book: &str) {
        if !valid_book_id(book) { return; }
        let Ok(_writer) = self.lock_writer() else { return; };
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
        assert_eq!(restored.pcm.iter().map(|sample| sample.to_bits()).collect::<Vec<_>>(),
            timed().pcm.iter().map(|sample| sample.to_bits()).collect::<Vec<_>>());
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
