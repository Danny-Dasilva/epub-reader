//! Saved PCM lives outside the resampling and audio callback paths.
use super::{cache_timings, CachedChunk, CachedSentence, VoiceChoice};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    ops::Range,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::SystemTime,
};

#[path = "../../android/src/prepared_speech_disk.rs"]
mod disk;
#[path = "../../android/src/model_cache.rs"]
mod models;

pub(super) const CAPTURE_LIMIT: usize = 2 * 1024 * 1024;
const DISK_ALLOWANCE: usize = 1024 * 1024 * 1024;

pub struct SpeechLocation {
    pub directory: PathBuf,
    pub book_id: String,
    store: disk::Store<SavedSentence>,
    observed: Mutex<ObservedSpeech>,
}

type SentencePosition = (usize, usize);
type SavedAudio = Arc<BTreeMap<SentencePosition, bool>>;

#[derive(Clone)]
struct ObservedSentence {
    position: SentencePosition,
    key: [u8; 32],
    aligned: bool,
}

#[derive(Default)]
struct ObservedSpeech {
    identity: Option<[u8; 32]>,
    records: VecDeque<ObservedSentence>,
    revision: u64,
    last: Option<(Option<SystemTime>, u64, SavedAudio)>,
}

impl SpeechLocation {
    pub fn new(directory: PathBuf, book_id: String) -> Self {
        let store = disk::Store::new(&directory.join("cache"), DISK_ALLOWANCE);
        Self { directory, book_id, store, observed: Mutex::default() }
    }

    fn set_identity(&self, identity: [u8; 32]) {
        if let Ok(mut observed) = self.observed.lock() {
            if observed.identity != Some(identity) {
                observed.identity = Some(identity);
                observed.records.clear();
                observed.revision = observed.revision.wrapping_add(1);
                observed.last = None;
            }
        }
    }

    fn note_record(&self, identity: [u8; 32], position: SentencePosition, key: [u8; 32], aligned: bool) {
        let Ok(mut observed) = self.observed.lock() else { return; };
        if observed.identity != Some(identity) { return; }
        observed.records.retain(|record| record.position != position);
        if observed.records.len() == disk::MAX_ENTRIES { observed.records.pop_front(); }
        observed.records.push_back(ObservedSentence { position, key, aligned });
        observed.revision = observed.revision.wrapping_add(1);
    }

    /// Present saved records and whether each record has acoustic word timings.
    pub fn observed_sentences(&self) -> Option<SavedAudio> {
        let observed = self.observed.lock().ok()?;
        if observed.records.is_empty() { return Some(Arc::default()); }
        drop(observed);
        let stamp = self.store.directory_stamp();
        let observed = self.observed.lock().ok()?;
        let revision = observed.revision;
        if let Some((last_stamp, last_revision, last)) = &observed.last {
            if *last_stamp == stamp && *last_revision == revision { return Some(last.clone()); }
        }
        let records = observed.records.clone();
        drop(observed);
        // Leave the producer free to confirm a write while the watcher checks
        // bounded filesystem metadata. Playback still validates PCM on read.
        let saved = self.store.saved(&self.book_id);
        let present: SavedAudio = Arc::new(records.into_iter().filter_map(|record|
            saved(&record.key)
                .then_some((record.position, record.aligned))).collect());
        if self.store.directory_stamp() != stamp { return None; }
        let mut observed = self.observed.lock().ok()?;
        if observed.revision != revision { return None; }
        observed.last = Some((stamp, revision, present.clone()));
        Some(present)
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct SavedChunk {
    frames: usize,
    // Keep exact timings, including sub-frame ASR times used by resampling.
    words: Vec<(Range<usize>, [u64; 2])>,
    warning: Option<String>,
    aligned: bool,
}

#[derive(Clone, Deserialize, Serialize)]
struct SavedSentence {
    chunks: Vec<SavedChunk>,
    aligned: bool,
}

#[derive(Clone)]
pub(super) struct PreparedSpeech {
    location: Arc<SpeechLocation>,
    identity: [u8; 32],
    requires_alignment: bool,
}

impl PreparedSpeech {
    pub fn open(
        location: Option<Arc<SpeechLocation>>,
        model: &Path,
        voice: VoiceChoice,
        speed: u32,
        precise: bool,
    ) -> Option<Self> {
        let location = location.filter(|location| disk::valid_book_id(&location.book_id))?;
        let requires_alignment = precise && !voice.times_own_words();
        let identity = voice_identity(model, voice, requires_alignment)?;
        let mut hash = Sha256::new();
        hash.update(format!("desktop-v1\0{voice:?}\0{identity:?}\0"));
        hash.update(
            if voice.fixed_generation_speed() {
                100u32
            } else {
                speed
            }
            .to_le_bytes(),
        );
        hash.update([u8::from(requires_alignment)]);
        let identity = hash.finalize().into();
        location.set_identity(identity);
        Some(Self { location, identity, requires_alignment })
    }

    pub fn key(&self, position: (usize, usize), text: &str) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(self.identity);
        hash.update((position.0 as u64).to_le_bytes());
        hash.update((position.1 as u64).to_le_bytes());
        hash.update(text.as_bytes());
        hash.finalize().into()
    }

    pub fn read(&self, position: SentencePosition, key: &[u8; 32], text: &str) -> Option<CachedSentence> {
        let record = self.location.store.read(&self.location.book_id, key)?;
        if record.pcm.iter().any(|sample| !sample.is_finite())
            || (self.requires_alignment && !record.metadata.aligned)
        {
            return None;
        }
        let mut pcm = record.pcm.into_iter();
        let mut prior = 0;
        let mut bytes = std::mem::size_of::<CachedSentence>();
        let mut chunks = Vec::with_capacity(record.metadata.chunks.len());
        for chunk in record.metadata.chunks {
            if chunk.frames == 0 || chunk.frames > pcm.len() {
                return None;
            }
            let words: Vec<_> = chunk
                .words
                .into_iter()
                .map(|(source, [start, end])| (source, f64::from_bits(start)..f64::from_bits(end)))
                .collect();
            if words.iter().any(|(_, time)| {
                !time.start.is_finite()
                    || !time.end.is_finite()
                    || time.start < 0.
                    || time.end <= time.start
            }) {
                return None;
            }
            if !words.is_empty() {
                if !cache_timings::valid_after(
                    text,
                    0,
                    chunk.frames,
                    prior,
                    words.iter().map(|(source, time)| {
                        (
                            source.clone(),
                            (time.start * 24_000.).round() as u64,
                            (time.end * 24_000.).round() as u64,
                        )
                    }),
                ) {
                    return None;
                }
                prior = words.last()?.0.end;
            }
            let samples: Vec<_> = pcm.by_ref().take(chunk.frames).collect();
            bytes = bytes.saturating_add(CachedChunk::cost(
                &samples,
                words.capacity(),
                chunk.warning.as_ref(),
            ));
            chunks.push(CachedChunk {
                pcm: samples,
                mapped: words,
                warning: chunk.warning,
                aligned: chunk.aligned,
            });
        }
        if chunks.is_empty() || pcm.len() != 0 || bytes > super::CHAPTER_CACHE_BYTES {
            return None;
        }
        self.location.note_record(self.identity, position, *key, record.metadata.aligned);
        Some(CachedSentence {
            chunks,
            aligned: record.metadata.aligned,
            bytes,
        })
    }

    pub fn enqueue(&self, position: SentencePosition, key: [u8; 32], sentence: Arc<CachedSentence>) {
        if sentence.bytes > CAPTURE_LIMIT || (self.requires_alignment && !sentence.aligned) {
            return;
        }
        type Job = (PreparedSpeech, SentencePosition, [u8; 32], Arc<CachedSentence>);
        static WRITER: OnceLock<Option<flume::Sender<Job>>> = OnceLock::new();
        let writer = WRITER.get_or_init(|| {
            let (sender, receiver) = flume::bounded::<Job>(1);
            std::thread::Builder::new()
                .name("prepared-speech-disk".into())
                .spawn(move || {
                    while let Ok((cache, position, key, sentence)) = receiver.recv() {
                        cache.save(position, key, &sentence, true, || true);
                    }
                })
                .ok()
                .map(|_| sender)
        });
        if let Some(writer) = writer {
            let _ = writer.try_send((self.clone(), position, key, sentence));
        }
    }

    /// The background chapter worker can confirm a disk spill before
    /// proceeding. Playback continues to use the non-blocking writer above.
    pub(super) fn save(&self, position: SentencePosition, key: [u8; 32], sentence: &CachedSentence, evict: bool,
        keep: impl FnOnce() -> bool) -> bool {
        if sentence.bytes > CAPTURE_LIMIT || (self.requires_alignment && !sentence.aligned) {
            return false;
        }
        let mut pcm = Vec::new();
        let chunks = sentence
            .chunks
            .iter()
            .map(|chunk| {
                pcm.extend_from_slice(&chunk.pcm);
                SavedChunk {
                    frames: chunk.pcm.len(),
                    words: chunk
                        .mapped
                        .iter()
                        .map(|(source, time)| {
                            (source.clone(), [time.start.to_bits(), time.end.to_bits()])
                        })
                        .collect(),
                    warning: chunk.warning.clone(),
                    aligned: chunk.aligned,
                }
            })
            .collect();
        let record = disk::Sentence {
            pcm,
            metadata: SavedSentence {
                chunks,
                aligned: sentence.aligned,
            },
        };
        let present = || {
            if !keep() { return false; }
            // Read the committed index, since another process can remove a
            // book while this process has an older library snapshot.
            #[derive(Deserialize)]
            struct Index {
                books: Vec<BookId>,
            }
            #[derive(Deserialize)]
            struct BookId {
                id: String,
            }
            fs::File::open(self.location.directory.join("library.json"))
                .ok()
                .and_then(|file| serde_json::from_reader::<_, Index>(file).ok())
                .is_some_and(|index| {
                    index
                        .books
                        .iter()
                        .any(|book| book.id == self.location.book_id)
                })
        };
        let result = if evict { self.location.store.write(&self.location.book_id, &key, record, present) }
            else { self.location.store.write_without_eviction(&self.location.book_id, &key, record, present) };
        let written = result.unwrap_or(false);
        if written { self.location.note_record(self.identity, position, key, sentence.aligned); }
        written
    }
}

pub fn remove_saved_speech(directory: &Path, book_id: &str) {
    disk::Store::<SavedSentence>::new(&directory.join("cache"), 0).remove_book(book_id);
}

fn voice_identity(model: &Path, voice: VoiceChoice, alignment: bool) -> Option<models::ModelKey> {
    let root = match voice {
        VoiceChoice::Phonon => model.to_owned(),
        VoiceChoice::Leokani => std::env::var_os("NARRATOR_LEOKANI_MODEL")?.into(),
        VoiceChoice::Sky => std::env::var_os("NARRATOR_SKY_MODEL")?.into(),
        VoiceChoice::Paradee(_) => super::paradee_directory(model),
        VoiceChoice::Mesm(_) => super::mesm_directory(model),
    };
    let mut files = Vec::new();
    if matches!(voice, VoiceChoice::Mesm(_)) { add_tree(super::paradee_directory(model), &mut files)?; }
    add_tree(root, &mut files)?;
    if matches!(voice, VoiceChoice::Sky | VoiceChoice::Leokani) {
        let (library, data) = crate::espeak_bundle::resolve().ok()?;
        files.push(library);
        add_tree(data?.join("espeak-ng-data"), &mut files)?;
    }
    if alignment {
        add_tree(super::alignment_directory(model), &mut files)?;
    }
    if voice != VoiceChoice::Phonon || alignment {
        if let Some(runtime) = std::env::var_os("ORT_DYLIB_PATH") {
            files.push(runtime.into());
        }
    }
    files.sort_unstable();
    files.dedup();
    models::ModelKey::inspect(files).ok()
}

fn add_tree(root: PathBuf, files: &mut Vec<PathBuf>) -> Option<()> {
    let mut directories = vec![root];
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(&directory).ok()? {
            let entry = entry.ok()?;
            let kind = entry.file_type().ok()?;
            // An unresolved symlink can hide an entire mutable model tree.
            // Keep normal synthesis available without reusing a stale key.
            let path = entry.path();
            if kind.is_symlink() && !fs::metadata(&path).ok()?.is_file() {
                return None;
            }
            if kind.is_dir() {
                directories.push(path.clone());
            }
            files.push(path);
            if files.len() > 4096 {
                return None;
            }
        }
        files.push(directory);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopens_chunk_audio_and_exact_highlight_timings() {
        let directory = std::env::temp_dir().join(format!(
            "narrator-desktop-saved-speech-{}",
            std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(directory.clone());
        let location = Arc::new(SpeechLocation::new(directory, "a".repeat(64)));
        let index = location.directory.join("library.json");
        let membership = serde_json::json!({ "books": [{ "id": location.book_id }] });
        fs::write(&index, membership.to_string()).unwrap();
        let open = || {
            let identity = [19; 32];
            location.set_identity(identity);
            PreparedSpeech { location: location.clone(), identity, requires_alignment: true }
        };
        let mut capture = super::super::SentenceCapture::new(CAPTURE_LIMIT);
        assert!(capture.add(
            &[0.1, -0.0, 0.2, -0.3, 0.],
            vec![(0..3, 0.0..4.25 / 24_000.0)],
            None,
            true
        ));
        assert!(capture.add(
            &[0., -0.1, 0.2],
            vec![(4..7, 0.25 / 24_000.0..2.75 / 24_000.0)],
            Some("Test diagnostic".into()),
            true
        ));
        let original = capture.finish(true).unwrap();
        let position = (0, 1);
        let key = open().key(position, "One two");
        assert!(!open().save(position, key, &original, false, || false));
        assert!(open().read(position, &key, "One two").is_none());
        assert!(location.observed_sentences().unwrap().is_empty());
        assert!(open().save(position, key, &original, false, || true));
        let reopened = open().read(position, &key, "One two").unwrap();
        assert_eq!(location.observed_sentences().unwrap().get(&position), Some(&true));
        assert!(reopened.aligned);
        assert_eq!(reopened.chunks.len(), original.chunks.len());
        for (actual, expected) in reopened.chunks.iter().zip(&original.chunks) {
            // Saved as sixteen-bit samples.
            assert_eq!(actual.pcm.len(), expected.pcm.len());
            assert!(actual.pcm.iter().zip(expected.pcm.iter()).all(|(saved, sample)| (saved - sample).abs() <= 0.5 / 32_768.));
            assert_eq!(actual.mapped, expected.mapped);
            assert_eq!(actual.warning, expected.warning);
            assert_eq!(actual.aligned, expected.aligned);
        }
        fs::write(index, r#"{"books":[]}"#).unwrap();
        remove_saved_speech(&location.directory, &location.book_id);
        assert!(!open().save(position, key, &original, false, || true));
        assert!(open().read(position, &key, "One two").is_none());
        assert!(location.observed_sentences().unwrap().is_empty());
    }
}
