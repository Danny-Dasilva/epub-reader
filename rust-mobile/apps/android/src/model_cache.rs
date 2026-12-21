//! Single-entry cache for heavyweight Android speech models.
//!
//! File identity changes invalidate the entry. The old model is dropped before
//! loading its replacement so selecting another voice cannot temporarily retain
//! two complete voice engines in this cache.
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

#[cfg(any(test, feature = "reader-sentence-cache"))]
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileIdentity {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(unix)]
    changed_seconds: i64,
    #[cfg(unix)]
    changed_nanoseconds: i64,
}

impl FileIdentity {
    fn from_metadata(meta: fs::Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Self {
            len: meta.len(),
            modified: meta.modified().ok(),
            #[cfg(unix)]
            device: meta.dev(),
            #[cfg(unix)]
            inode: meta.ino(),
            #[cfg(unix)]
            changed_seconds: meta.ctime(),
            #[cfg(unix)]
            changed_nanoseconds: meta.ctime_nsec(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelKey(Vec<(PathBuf, Option<FileIdentity>)>);

impl ModelKey {
    /// Missing files are represented explicitly so installing an optional
    /// frontend later invalidates an older fallback-only cached engine.
    pub fn inspect(paths: impl IntoIterator<Item = impl AsRef<Path>>) -> io::Result<Self> {
        let mut files = Vec::new();
        for path in paths {
            let path = path.as_ref();
            let identity = match fs::metadata(path) {
                Ok(meta) => Some(FileIdentity::from_metadata(meta)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error),
            };
            files.push((path.to_owned(), identity));
        }
        Ok(Self(files))
    }

    /// Android can relocate the same eSpeak binary when replacing the APK.
    /// Retain metadata identity for the voice files and compare eSpeak by its bytes.
    #[cfg(any(test, feature = "reader-sentence-cache"))]
    pub fn speech_cache_fingerprint(&self) -> Option<[u8; 32]> {
        use std::io::Write;
        let is_espeak = |path: &Path| path.file_name().is_some_and(|name| name == "libespeak-ng.so");
        let (library, identity) = self.0.iter().find(|(path, _)| is_espeak(path))?;
        let library_digest = library_content(library, identity.as_ref()?)?;
        let mut hash = Sha256::new();
        for file in &self.0 {
            if file.0 == *library {
                hash.update(b"espeak\0");
                hash.update(library_digest);
            } else {
                hash.update(b"file\0");
                write!(hash, "{file:?}\0").ok()?;
            }
        }
        Some(hash.finalize().into())
    }
}

#[cfg(any(test, feature = "reader-sentence-cache"))]
fn library_content(path: &Path, identity: &FileIdentity) -> Option<[u8; 32]> {
    use std::io::Read;
    struct CachedLibrary {
        path: PathBuf,
        identity: FileIdentity,
        digest: [u8; 32],
    }
    static CONTENT: Mutex<Option<CachedLibrary>> = Mutex::new(None);
    if let Some(cached) = CONTENT.lock().ok()?.as_ref()
        .filter(|cached| cached.path == path && &cached.identity == identity)
    {
        return Some(cached.digest);
    }
    let mut file = fs::File::open(path).ok()?;
    let before = file.metadata().ok()?;
    if !before.is_file() || FileIdentity::from_metadata(before) != *identity {
        return None;
    }
    let mut hash = Sha256::new();
    if io::copy(&mut file.by_ref().take(identity.len.saturating_add(1)), &mut hash).ok()? != identity.len
        || FileIdentity::from_metadata(file.metadata().ok()?) != *identity {
        return None;
    }
    let digest = hash.finalize().into();
    *CONTENT.lock().ok()? = Some(CachedLibrary { path: path.to_owned(), identity: identity.clone(), digest });
    Some(digest)
}

pub struct ModelCache<K, V> {
    entry: Option<(K, V)>,
}

impl<K: PartialEq, V> ModelCache<K, V> {
    pub const fn new() -> Self {
        Self { entry: None }
    }

    /// A failed replacement leaves the cache empty, never a mismatched model.
    pub fn get_or_try_load<E>(
        &mut self,
        key: K,
        load: impl FnOnce() -> Result<V, E>,
    ) -> Result<&mut V, E> {
        if self.entry.as_ref().is_none_or(|(old, _)| *old != key) {
            self.entry = None;
            self.entry = Some((key, load()?));
        }
        Ok(&mut self.entry.as_mut().expect("loaded or reused").1)
    }

    pub fn clear(&mut self) {
        self.entry = None;
    }
}

/// Run on a background thread. Waiting for the voice lock ensures that an
/// active playback session cannot have either model removed underneath it.
/// Always acquire locks in the same order as playback.
pub fn trim_when_idle<K: PartialEq, V, A: PartialEq, B>(
    voices: &Mutex<ModelCache<K, V>>,
    aligners: &Mutex<ModelCache<A, B>>,
) {
    if let Ok(mut voice) = voices.lock() {
        voice.clear();
        if let Ok(mut aligner) = aligners.lock() {
            aligner.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct DropCount(Arc<AtomicUsize>);
    impl Drop for DropCount {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn saved_speech_follows_identical_espeak_bytes_across_package_replacement() {
        let root = std::env::temp_dir().join(format!("narrator-speech-library-{}", std::process::id()));
        let first_package = root.join("first");
        let second_package = root.join("second");
        fs::create_dir_all(&first_package).unwrap();
        fs::create_dir_all(&second_package).unwrap();
        let model = root.join("voice.onnx");
        let first_library = first_package.join("libespeak-ng.so");
        let second_library = second_package.join("libespeak-ng.so");
        fs::write(&model, b"model").unwrap();
        fs::write(&first_library, b"first").unwrap();
        fs::write(&second_library, b"first").unwrap();

        let first = ModelKey::inspect([&model, &first_library]).unwrap();
        let relocated = ModelKey::inspect([&model, &second_library]).unwrap();
        assert_ne!(first, relocated);
        let stable = first.speech_cache_fingerprint().unwrap();
        assert_eq!(relocated.speech_cache_fingerprint(), Some(stable));
        assert!(ModelKey::inspect([&model]).unwrap().speech_cache_fingerprint().is_none());

        fs::write(root.join("next"), b"other").unwrap();
        fs::rename(root.join("next"), &second_library).unwrap();
        let changed = ModelKey::inspect([&model, &second_library]).unwrap();
        assert_ne!(changed.speech_cache_fingerprint().unwrap(), stable);

        fs::write(root.join("next"), b"other").unwrap();
        fs::rename(root.join("next"), &model).unwrap();
        let changed_model = ModelKey::inspect([&model, &first_library]).unwrap();
        assert_ne!(changed_model.speech_cache_fingerprint().unwrap(), stable);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reuses_matching_model_and_drops_before_replacement() {
        let drops = Arc::new(AtomicUsize::new(0));
        let mut cache = ModelCache::new();
        cache
            .get_or_try_load("a", || Ok::<_, ()>(DropCount(drops.clone())))
            .unwrap();
        cache
            .get_or_try_load("a", || -> Result<DropCount, ()> { panic!("reloaded") })
            .unwrap();
        cache
            .get_or_try_load("b", || {
                assert_eq!(drops.load(Ordering::SeqCst), 1);
                Ok::<_, ()>(DropCount(drops.clone()))
            })
            .unwrap();
        cache.clear();
        assert_eq!(drops.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn failed_load_does_not_leave_a_stale_engine() {
        let mut cache = ModelCache::new();
        *cache.get_or_try_load("a", || Ok::<_, ()>(1)).unwrap() = 3;
        assert!(cache.get_or_try_load("b", || Err::<i32, _>(())).is_err());
        assert_eq!(*cache.get_or_try_load("a", || Ok::<_, ()>(7)).unwrap(), 7);
    }

    #[test]
    fn replacement_and_optional_file_creation_change_key() {
        let dir = std::env::temp_dir().join(format!("reader-model-key-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let model = dir.join("model");
        let optional = dir.join("optional");
        fs::write(&model, b"old").unwrap();
        let first = ModelKey::inspect([&model, &optional]).unwrap();
        fs::write(dir.join("replacement"), b"new").unwrap();
        fs::rename(dir.join("replacement"), &model).unwrap();
        let replaced = ModelKey::inspect([&model, &optional]).unwrap();
        assert_ne!(first, replaced);
        fs::write(&optional, b"frontend").unwrap();
        assert_ne!(replaced, ModelKey::inspect([&model, &optional]).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn memory_trim_waits_until_active_playback_releases_the_model() {
        let voices = Arc::new(Mutex::new(ModelCache::new()));
        let aligners = Arc::new(Mutex::new(ModelCache::new()));
        let drops = Arc::new(AtomicUsize::new(0));
        let mut playing = voices.lock().unwrap();
        playing
            .get_or_try_load("voice", || Ok::<_, ()>(DropCount(drops.clone())))
            .unwrap();
        aligners
            .lock()
            .unwrap()
            .get_or_try_load("aligner", || Ok::<_, ()>(DropCount(drops.clone())))
            .unwrap();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let v = voices.clone();
        let a = aligners.clone();
        let worker = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            trim_when_idle(&v, &a);
            done_tx.send(()).unwrap();
        });
        started_rx.recv().unwrap();
        assert!(done_rx.try_recv().is_err());
        assert_eq!(drops.load(Ordering::SeqCst), 0);
        drop(playing);
        done_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        worker.join().unwrap();
        assert_eq!(drops.load(Ordering::SeqCst), 2);
    }
}
