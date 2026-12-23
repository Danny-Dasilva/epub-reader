use gpui_mobile::android::jni as bridge;
use jni::objects::{JClass, JValue};
use jni::refs::Global;
use reader_epub::Book;
use reader_library::{Library, Progress};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{Sender, channel},
};
#[cfg(any(feature = "benchmark-sentence-stage", feature = "benchmark-cold-align-overlap", feature = "benchmark-phonon-pipeline", feature = "benchmark-pipeline-first-write", feature = "benchmark-phonon-deferred-windowed"))]
use std::sync::mpsc::sync_channel;

#[path = "job_claim.rs"]
mod job_claim;
#[path = "drain_result.rs"]
mod drain_result;
#[path = "sentence_failure.rs"]
mod sentence_failure;
#[path = "job_wait.rs"]
mod job_wait;
#[cfg(feature = "benchmark-sentence-stage")]
#[path = "sentence_stage.rs"]
mod sentence_stage;
#[cfg(feature = "reader-prefetch-stage")]
#[path = "prefetch_stage.rs"]
mod prefetch_stage;
#[cfg(all(feature = "reader-prefetch-stage", any(feature = "benchmark-sentence-stage", feature = "benchmark-phonon-deferred-windowed", feature = "benchmark-phonon-pipeline", feature = "benchmark-phonon-long-stream", feature = "benchmark-cold-align-overlap")))]
compile_error!("reader-prefetch-stage cannot be combined with other experimental audio transports");
#[cfg(all(feature = "benchmark-sentence-cache", any(feature = "benchmark-phonon-pipeline", feature = "benchmark-cold-align-overlap", feature = "benchmark-lazy-align", feature = "benchmark-phonon-deferred-windowed", feature = "benchmark-phonon-long-stream", feature = "benchmark-phonon-windowed-align", feature = "benchmark-leokani-primed")))]
compile_error!("benchmark-sentence-cache cannot be combined with alternate synthesis or alignment experiments");
#[cfg(any(feature = "benchmark-cold-align-overlap", feature = "benchmark-phonon-pipeline", feature = "benchmark-phonon-deferred-windowed"))]
#[path = "align_worker.rs"]
mod align_worker;
#[cfg(all(feature = "benchmark-lazy-align", any(feature = "benchmark-cold-align-overlap", feature = "benchmark-phonon-pipeline")))]
compile_error!("benchmark-lazy-align cannot be combined with other experimental aligner paths");
#[cfg(all(feature = "benchmark-phonon-windowed-align", any(feature = "benchmark-lazy-align", feature = "benchmark-cold-align-overlap", feature = "benchmark-phonon-pipeline", feature = "benchmark-phonon-long-stream")))]
compile_error!("benchmark-phonon-windowed-align requires the normal full-sentence path");
#[cfg(feature = "benchmark-phonon-windowed-align")]
#[path = "phonon_window_policy.rs"]
mod phonon_window_policy;
#[cfg(feature = "benchmark-phonon-deferred-windowed")]
#[path = "deferred_align_gate.rs"]
mod deferred_align_gate;
#[cfg(feature = "benchmark-phonon-startup-align")]
#[path = "startup_align.rs"]
mod startup_align;
#[cfg(all(feature = "benchmark-phonon-deferred-windowed", any(feature = "benchmark-cold-align-overlap", feature = "benchmark-lazy-align", feature = "benchmark-phonon-pipeline", feature = "benchmark-phonon-long-stream", feature = "benchmark-phonon-windowed-align", feature = "benchmark-sentence-stage")))]
compile_error!("deferred windowed alignment requires the normal sentence queue and an exclusive aligner");
#[cfg(feature = "benchmark-lazy-align")]
#[path = "lazy_align.rs"]
mod lazy_align;
#[cfg(any(feature = "benchmark-phonon-long-stream", feature = "experimental-sky"))]
#[path = "phonon_long_stream.rs"]
mod phonon_long_stream;
#[cfg(all(feature = "benchmark-phonon-long-stream", any(feature = "benchmark-cold-align-overlap", feature = "benchmark-phonon-pipeline", feature = "benchmark-sentence-stage")))]
compile_error!("benchmark-phonon-long-stream cannot be combined with experimental alignment pipelines or sentence staging");
#[cfg(all(feature = "benchmark-phonon-pipeline", any(feature = "benchmark-cold-align-overlap", feature = "benchmark-sentence-stage")))]
compile_error!("benchmark-phonon-pipeline cannot be combined with cold alignment or sentence staging");
#[cfg(all(any(feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer"), feature = "benchmark-pipeline-first-write"))]
compile_error!("aligned prebuffer cannot wait for first write while collecting later sentences");
#[cfg(all(feature = "benchmark-default-phonon-prebuffer", any(feature = "benchmark-phonon-pipeline", feature = "benchmark-phonon-deferred-windowed")))]
compile_error!("default-path prebuffer cannot use alternate Phonon pipelines");
#[cfg(all(feature = "benchmark-phonon-short-prebuffer", feature = "benchmark-phonon-medium-prebuffer"))]
compile_error!("choose only one Phonon prebuffer deadline");
#[cfg(any(feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer"))]
#[path = "aligned_prebuffer.rs"]
mod aligned_prebuffer;
#[cfg(all(feature = "benchmark-short-stream", any(feature = "benchmark-phonon-pipeline", feature = "benchmark-leokani-primed")))]
compile_error!("benchmark-short-stream cannot be combined with experimental Phonon pipeline or Leokani priming");
pub use job_wait::PlaybackEnd;
#[path = "model_cache.rs"]
mod model_cache;
#[path = "model_rate.rs"]
mod model_rate;
#[path = "pcm_queue.rs"]
mod pcm_queue;
#[path = "active_queue.rs"]
mod active_queue;
#[path = "prepare_guard.rs"]
mod prepare_guard;
use crate::position_sample;
#[path = "probe_key.rs"]
mod probe_key;
#[path = "leokani_chunk_mapping.rs"]
mod leokani_chunk_mapping;
#[path = "leokani_warning.rs"]
mod leokani_warning;
#[cfg(feature = "benchmark-leokani-primed")]
#[path = "leokani_primed.rs"]
mod leokani_primed;
// The existing generic trace numbers one synthesis request as one sentence;
// a grouped request would silently mislabel all subsequent trace rows.
#[cfg(all(feature = "benchmark-leokani-primed", feature = "benchmark-sentence-trace"))]
compile_error!("benchmark-leokani-primed cannot be combined with benchmark-sentence-trace");
#[cfg(all(feature = "benchmark-sky-model-timing", any(feature = "benchmark-phonon-pipeline", feature = "benchmark-cold-align-overlap", feature = "benchmark-phonon-deferred-windowed")))]
compile_error!("Sky model-timing diagnostics require the normal Sky producer");
#[path = "timeline_prune.rs"]
mod timeline_prune;

const CLASS: &str = "dev.gpui.mobile.NarratorAudio";
static AUDIO_CLASS: OnceLock<Global<JClass<'static>>> = OnceLock::new();
fn init_audio_class() -> Result<(), String> {
    if AUDIO_CLASS.get().is_some() {
        return Ok(());
    }
    let class = bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        env.new_global_ref(&class).map_err(|e| e.to_string())
    })?;
    let _ = AUDIO_CLASS.set(class);
    Ok(())
}
fn cached_audio_class() -> Result<&'static JClass<'static>, String> {
    AUDIO_CLASS
        .get()
        .map(|x| &**x)
        .ok_or_else(|| "Audio class not initialized".into())
}

struct LeokaniEngine {
    tts: reader_tts::leokani::Leokani,
    frontend: reader_tts::espeak::Espeak,
    contextual: Option<reader_tts::g2p_context::ContextG2p>,
}
struct SkyEngine { tts: reader_tts::sky_v3::SkyV3, frontend: reader_tts::espeak::Espeak }
enum WaveformEngine {
    Paradee(reader_tts::Paradee),
    Kale(reader_tts::kale::Kale),
    Mesm(Box<reader_tts::mesm::Mesm>),
}
impl WaveformEngine {
    /// Kale reports no word timings; the others time their own words.
    fn synthesize(&mut self, text: &str, speed: f32) -> Result<reader_tts::model_timing::SpokenAudio, String> {
        match self {
            Self::Paradee(engine) => engine.synthesize(text, speed),
            Self::Kale(engine) => engine.synthesize(text, speed)
                .map(|pcm| reader_tts::model_timing::SpokenAudio { pcm, words: Vec::new() }),
            Self::Mesm(engine) => engine.synthesize(text, speed),
        }.map_err(|error| error.to_string())
    }
}
enum VoiceEngine {
    Phonon(reader_tts::Phonon),
    Leokani(LeokaniEngine),
    Waveform(WaveformEngine),
    #[cfg(feature = "experimental-sky")]
    Sky(SkyEngine),
}
impl VoiceEngine {
    fn sample_rate(&self) -> u32 {
        match self {
            Self::Phonon(engine) => engine.sample_rate(),
            Self::Leokani(engine) => engine.tts.sample_rate(),
            Self::Waveform(_) => reader_tts::paradee::SAMPLE_RATE,
            #[cfg(feature = "experimental-sky")]
            Self::Sky(engine) => engine.tts.sample_rate(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct VoiceKey {
    voice: Voice,
    files: model_cache::ModelKey,
}
static PLAYBACK: Mutex<model_cache::ModelCache<VoiceKey, VoiceEngine>> =
    Mutex::new(model_cache::ModelCache::new());
// Output sessions remain serialized even if voice ownership is later narrowed
// to synthesis, so an old worker cannot interrupt a replacement AudioTrack.
static PLAYBACK_SESSION: Mutex<()> = Mutex::new(());
#[path = "cancellable_lock.rs"]
mod cancellable_lock;
static ALIGNER: Mutex<
    model_cache::ModelCache<model_cache::ModelKey, reader_align::Wav2VecAligner>,
> = Mutex::new(model_cache::ModelCache::new());

#[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[path = "chapter_preload_worker.rs"]
pub(crate) mod chapter_preload_worker;

#[derive(Clone)]
pub struct TimedWord {
    pub chapter: usize,
    pub start: u64,
    pub end: u64,
    pub source: Range<usize>,
    pub timing_source: crate::highlight_transition::TimingSource,
}
/// Convert model-reported timings to the chapter's source positions. `start` is
/// where the accompanying PCM begins within the sentence.
fn model_words(words: &[reader_tts::leokani::WordTiming], chapter: usize, source_offset: usize, start: usize) -> Vec<TimedWord> {
    words.iter().map(|word| TimedWord {
        chapter,
        start: word.samples.start.saturating_sub(start) as u64,
        end: word.samples.end.saturating_sub(start) as u64,
        source: source_offset + word.source_bytes.start..source_offset + word.source_bytes.end,
        timing_source: crate::highlight_transition::TimingSource::Model,
    }).collect()
}
/// The words a CTC aligner should find in a waveform voice's PCM.
fn alignment_transcript(waveform: bool, text: &str) -> Result<Vec<reader_align::SpokenWord>, String> {
    let words = reader_tts::transcript::normalize_with_source_ranges(text);
    // The waveform frontends read symbols and number forms that the general
    // transcript rejects.
    let words = if waveform {
        words.or_else(|_| reader_tts::paradee::spoken_words(text).map_err(|error| error.to_string()))
    } else { words };
    Ok(words?.into_iter().map(|word| reader_align::SpokenWord { spoken: word.spoken, source: word.source }).collect())
}
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[derive(Clone, Debug)]
enum SentenceCacheInput {
    Leokani { phonemes: String, provenance: Option<Vec<reader_tts::leokani::WordMapping>>, provenance_complete: bool, speed_percent: u32 },
    Phonon { aligner: Option<model_cache::ModelKey> },
    Waveform { speed_percent: u32, aligner: Option<model_cache::ModelKey> },
    #[cfg(feature = "experimental-sky")]
    Sky { speed_percent: u32, aligner: Option<model_cache::ModelKey> },
}
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
impl PartialEq for SentenceCacheInput {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Leokani { phonemes: a, provenance: ap, provenance_complete: ac, speed_percent: ar }, Self::Leokani { phonemes: b, provenance: bp, provenance_complete: bc, speed_percent: br }) => a == b && ap == bp && ac == bc && ar == br,
            (Self::Phonon { aligner: a }, Self::Phonon { aligner: b }) => a == b,
            (Self::Waveform { speed_percent: a, aligner: aa }, Self::Waveform { speed_percent: b, aligner: ba }) => a == b && aa == ba,
            #[cfg(feature = "experimental-sky")]
            (Self::Sky { speed_percent: a, aligner: aa }, Self::Sky { speed_percent: b, aligner: ba }) => a == b && aa == ba,
            _ => false,
        }
    }
}
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
type SentenceCacheKey = crate::sentence_cache::CacheKey<Book, VoiceKey, SentenceCacheInput>;
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[derive(Clone)]
struct CachedSentence {
    pcm: Vec<f32>, words: Vec<TimedWord>, sample_rate: u32, aligned: bool, warning: Option<&'static str>,
    frames: u64,
    #[cfg(feature = "experimental-preload-disk-cache")]
    disk_pcm: Option<Arc<prefetch_stage::pcm_spool::Slot>>,
}
#[cfg(all(feature = "diagnostic-cached-output-digest", feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
fn log_cached_output(chapter: usize, sentence: usize, cached: &CachedSentence) {
    use sha2::{Digest, Sha256};
    let mut pcm = Sha256::new();
    for sample in &cached.pcm { pcm.update(sample.to_le_bytes()); }
    let mut words = Sha256::new();
    for word in &cached.words {
        for value in [word.chapter as u64, word.start, word.end, word.source.start as u64, word.source.end as u64] {
            words.update(value.to_le_bytes());
        }
        words.update([match word.timing_source {
            crate::highlight_transition::TimingSource::Model => 0,
            crate::highlight_transition::TimingSource::Alignment => 1,
        }]);
    }
    log::info!("preload_contention cached_output_digest chapter={chapter} sentence={sentence} frames={} words={} pcm={:x} timing={:x}",
        cached.pcm.len(), cached.words.len(), pcm.finalize(), words.finalize());
}
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
impl CachedSentence {
    fn materialize(mut self, key: &SentenceCacheKey, alive: &AtomicBool, allowed: &AtomicBool) -> Option<Self> {
        #[cfg(feature = "experimental-preload-disk-cache")]
        if let Some(slot) = self.disk_pcm.take() {
            #[cfg(feature = "diagnostic-preload-disk-corruption")]
            {
                static CORRUPT_ONCE: AtomicBool = AtomicBool::new(true);
                if CORRUPT_ONCE.swap(false, Ordering::AcqRel) {
                    if let Err(error) = slot.corrupt_for_diagnostic() { log::warn!("Diagnostic corruption failed: {error}"); }
                }
            }
            match slot.read(alive, allowed) {
                Ok(Some(pcm)) => self.pcm = pcm,
                Ok(None) => return None,
                Err(error) => {
                    log::warn!("Retained speech could not be read: {error}");
                    if let Ok(mut cache) = SENTENCE_CACHE.lock() {
                        let removed = cache.remove_if(key, |entry| entry.disk_pcm.as_ref().is_some_and(|current| Arc::ptr_eq(current, &slot)));
                        #[cfg(feature = "diagnostic-preload-disk-corruption")]
                        log::info!("preload_disk_corruption chapter={} sentence={} evicted={removed}", key.chapter, key.sentence);
                        #[cfg(not(feature = "diagnostic-preload-disk-corruption"))]
                        let _ = removed;
                    }
                    return None;
                }
            }
        }
        #[cfg(not(feature = "experimental-preload-disk-cache"))]
        let _ = (key, alive, allowed);
        Some(self)
    }
}
#[cfg(all(feature = "experimental-preload-disk-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
static PRELOAD_DISK: Mutex<Option<Arc<prefetch_stage::pcm_spool::Spool>>> = Mutex::new(None);
#[cfg(all(feature = "experimental-preload-disk-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
fn initialize_preload_disk() {
    let Ok(mut owner) = PRELOAD_DISK.lock() else { return; };
    if owner.is_some() { return; }
    if let Some((directory, available)) = prefetch_cache() {
        // Leave half the current disk allowance for the playback spool.
        #[cfg(not(feature = "diagnostic-small-preload-disk"))]
        let capacity = (available / 2).min(32 * 1024 * 1024) & !3;
        #[cfg(feature = "diagnostic-small-preload-disk")]
        let capacity = (available / 2).min(256 * 1024) & !3;
        if capacity >= 4 {
            if let Ok(spool) = prefetch_stage::pcm_spool::Spool::new(std::path::Path::new(&directory), capacity, 8 * 1024 * 1024) {
                *owner = Some(Arc::new(spool));
            }
        }
    }
}

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[path = "prepared_speech_disk.rs"]
mod prepared_speech_disk;

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[derive(Clone)]
struct PreparedDisk {
    files: prepared_speech_disk::Store,
    library: Arc<Library>,
    book_id: String,
    observed: SavedSpeech,
}

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[derive(Clone, Default)]
pub(crate) struct SavedSpeech(Arc<Mutex<ObservedSpeech>>);

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[derive(Clone)]
struct SavedRecord {
    location: (usize, usize),
    digest: [u8; 32],
    voice: Arc<VoiceKey>,
    speed: Option<u32>,
    aligner: Option<model_cache::ModelKey>,
    frames: u64,
    sample_rate: u32,
    aligned: bool,
}

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
impl SavedRecord {
    fn new(key: &SentenceCacheKey, digest: [u8; 32], frames: usize, sample_rate: u32, aligned: bool) -> Self {
        let (speed, aligner) = match &key.input {
            SentenceCacheInput::Leokani { speed_percent, .. } => (Some(*speed_percent), None),
            SentenceCacheInput::Phonon { aligner } => (None, aligner.clone()),
            SentenceCacheInput::Waveform { speed_percent, aligner } => (Some(*speed_percent), aligner.clone()),
            #[cfg(feature = "experimental-sky")]
            SentenceCacheInput::Sky { speed_percent, aligner } => (Some(*speed_percent), aligner.clone()),
        };
        Self { location: (key.chapter, key.sentence), digest, voice: key.voice.clone(), speed, aligner,
            frames: frames as u64, sample_rate, aligned }
    }

    fn matches(&self, voice: &VoiceKey, speed: u32, alignment: Option<Option<&model_cache::ModelKey>>) -> bool {
        self.voice.as_ref() == voice && self.speed.is_none_or(|stored| stored == speed)
            && (!voice.voice.forced_alignment() || crate::sentence_cache::matches_alignment_key(alignment, self.aligner.as_ref()))
    }
}

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[derive(Default)]
struct ObservedSpeech {
    records: std::collections::VecDeque<SavedRecord>,
    present: Arc<Vec<SavedRecord>>,
    stamp: Option<std::time::SystemTime>,
    revision: u64,
}

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
impl PreparedDisk {
    fn for_book(library: Arc<Library>, book_id: Option<String>, observed: SavedSpeech) -> Option<Self> {
        #[cfg(feature = "experimental-preload-disk-cache")]
        if !cfg!(any(feature = "benchmark", feature = "diagnostic-preload-disk-corruption"))
            && (!cfg!(feature = "diagnostic-small-preload-cache") || cfg!(feature = "diagnostic-saved-preload-pressure")) {
            let book_id = book_id.filter(|id| prepared_speech_disk::valid_book_id(id))?;
            let (root, available) = prefetch_cache()?;
            return Some(Self { files: prepared_speech_disk::Store::new(std::path::Path::new(&root), available), library, book_id, observed });
        }
        let _ = (library, book_id, observed);
        None
    }

    fn note_record(&self, record: SavedRecord) {
        let Ok(mut observed) = self.observed.0.lock() else { return; };
        if let Some(existing) = observed.records.iter_mut().find(|stored| stored.digest == record.digest) {
            if existing.frames == record.frames && existing.sample_rate == record.sample_rate
                && existing.aligned == record.aligned { return; }
            *existing = record;
        } else {
            if observed.records.len() == prepared_speech_disk::MAX_ENTRIES { observed.records.pop_front(); }
            observed.records.push_back(record);
        }
        observed.stamp = None;
        observed.revision = observed.revision.wrapping_add(1);
    }

    fn present_records(&self) -> Option<Arc<Vec<SavedRecord>>> {
        let stamp = self.files.directory_stamp();
        let (revision, mut records) = {
            let observed = self.observed.0.lock().ok()?;
            if observed.records.is_empty() || (stamp.is_some() && observed.stamp == stamp) {
                return Some(observed.present.clone());
            }
            (observed.revision, observed.records.clone())
        };
        // Metadata probes run off the UI thread without blocking the writer
        // or producer from registering newly verified speech.
        let saved = self.files.saved(&self.book_id);
        records.retain(|record| saved(&record.digest));
        let mut observed = self.observed.0.lock().ok()?;
        if observed.revision == revision {
            observed.present = Arc::new(records.iter().cloned().collect());
            observed.records = records;
            observed.stamp = stamp;
            observed.revision = observed.revision.wrapping_add(1);
        }
        Some(observed.present.clone())
    }

    fn include_saved(&self, inventory: &mut RetainedInventory, voice: &VoiceKey, speed: u32,
        alignment: Option<Option<&model_cache::ModelKey>>) {
        let Some(records) = self.present_records() else { return; };
        for record in records.iter().filter(|record| record.matches(voice, speed, alignment)) {
            if !inventory.locations.contains(&record.location) {
                inventory.saved.insert(record.location);
                if record.aligned { inventory.saved_aligned.insert(record.location); }
            }
            // Complete verified PCM supplies a duration even when it has
            // moved out of the working cache. CachedDurations handles
            // duplicate lengths and conflicting variants by location.
            inventory.durations.record(record.location, record.frames, record.sample_rate);
        }
    }

    fn key(key: &SentenceCacheKey, rate: u32, text: &str, offset: usize) -> [u8; 32] {
        Self::key_with_voice(key, rate, text, offset, key.voice.files.speech_cache_fingerprint())
    }

    fn key_with_voice(
        key: &SentenceCacheKey, rate: u32, text: &str, offset: usize, stable_files: Option<[u8; 32]>,
    ) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        // Bump the format if synthesis, provenance or normalization changes.
        let mut hash = Sha256::new();
        if let Some(files) = stable_files {
            hash.update(format!("v2\0{:?}\0", key.voice.voice));
            hash.update(files);
        } else {
            hash.update(format!("v1\0{:?}\0", key.voice));
        }
        // Keep existing Paradee clips addressable after sharing the synthesis path with Kale.
        let mut input = format!("{:?}", key.input);
        if key.voice.voice.paradee_speaker().is_some() {
            input = input.replacen("Waveform", "Paradee", 1);
        }
        hash.update(format!("{input}\0{}\0{}\0{rate}\0{offset}\0", key.chapter, key.sentence));
        if key.voice.voice.paradee_speaker().is_some() {
            hash.update(b"paradee-pcm-v3\0");
        } else if matches!(key.voice.voice, Voice::Mesm(_)) {
            hash.update(b"mesm-pcm-v1\0");
        }
        hash.update(text.as_bytes());
        hash.finalize().into()
    }

    fn load(&self, key: &SentenceCacheKey, rate: u32, text: &str, offset: usize, alive: &AtomicBool, allowed: &AtomicBool) -> Option<CachedSentence> {
        use prepared_speech_disk::Warning;
        if !alive.load(Ordering::Acquire) || !allowed.load(Ordering::Acquire) { return None; }
        let disk_key = Self::key(key, rate, text, offset);
        let (disk_key, stored) = if let Some(stored) = self.files.read(&self.book_id, &disk_key) {
            (disk_key, stored)
        } else {
            // An older entry can still be checked using the original key when
            // its model and native library paths have not changed.
            let legacy = Self::key_with_voice(key, rate, text, offset, None);
            if legacy == disk_key { return None; }
            (legacy, self.files.read(&self.book_id, &legacy)?)
        };
        if stored.metadata.rate != rate || !alive.load(Ordering::Acquire) || !allowed.load(Ordering::Acquire) { return None; }
        let warning = match stored.metadata.warning {
            None => None,
            Some(Warning::IncompleteModelTiming) => leokani_warning::message(false, true),
            #[cfg(feature = "experimental-sky")]
            Some(Warning::UnsupportedTranscript) => Some(SKY_SENTENCE_WARNING),
            #[cfg(not(feature = "experimental-sky"))]
            Some(Warning::UnsupportedTranscript) => return None,
        };
        let words: Vec<_> = stored.metadata.words.into_iter().map(|word| TimedWord {
            chapter: key.chapter, start: word.start, end: word.end, source: word.source,
            timing_source: if word.aligned { crate::highlight_transition::TimingSource::Alignment }
                else { crate::highlight_transition::TimingSource::Model },
        }).collect();
        if !valid_cached_audio(key, &stored.pcm, &words, text, offset, warning) { return None; }
        let frames = stored.pcm.len();
        let aligned = !words.is_empty() && words.iter().all(|word| word.timing_source == crate::highlight_transition::TimingSource::Alignment);
        self.note_record(SavedRecord::new(key, disk_key, frames, rate, aligned));
        #[cfg(feature = "diagnostic-saved-preload-pressure")]
        log::info!("prepared_speech_pressure restored chapter={} sentence={} words={} frames={frames} rate={rate}",
            key.chapter, key.sentence, words.len());
        Some(CachedSentence { frames: frames as u64, pcm: stored.pcm, words, sample_rate: rate, warning, aligned,
            #[cfg(feature = "experimental-preload-disk-cache")]
            disk_pcm: None })
    }

    fn save(&self, record: SavedRecord, rate: u32, pcm: &[f32], words: &[TimedWord],
        warning: Option<&'static str>, preloading: bool, evict: bool) -> bool {
        use prepared_speech_disk::{Metadata, Sentence, Warning, Word};
        // The exact disk size (including the header and timings) is checked
        // by the store. Reject large PCM before copying for background writes.
        if pcm.len() >= 512 * 1024 { return false; }
        type Job = (PreparedDisk, SavedRecord, Sentence);
        static BACKGROUND: OnceLock<Option<std::sync::mpsc::SyncSender<Job>>> = OnceLock::new();
        static WRITING: AtomicBool = AtomicBool::new(false);
        let sender = if preloading { None } else {
            let sender = BACKGROUND.get_or_init(|| {
                let (sender, receiver) = std::sync::mpsc::sync_channel::<Job>(1);
                std::thread::Builder::new().name("prepared-speech".into()).spawn(move || {
                    while let Ok((disk, record, sentence)) = receiver.recv() {
                        disk.write(record, sentence, true);
                        WRITING.store(false, Ordering::Release);
                    }
                }).ok().map(|_| sender)
            }).as_ref();
            let Some(sender) = sender else { return false; };
            if WRITING.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() { return false; }
            Some(sender)
        };
        let metadata = Metadata { rate, warning: warning.map(|warning| {
            if Some(warning) == leokani_warning::message(false, true) { Warning::IncompleteModelTiming }
            else { Warning::UnsupportedTranscript }
        }), words: words.iter().map(|word| Word { start: word.start, end: word.end, source: word.source.clone(),
            aligned: word.timing_source == crate::highlight_transition::TimingSource::Alignment }).collect() };
        let sentence = Sentence { pcm: pcm.to_vec(), metadata };
        if let Some(sender) = sender {
            if sender.try_send((self.clone(), record, sentence)).is_err() { WRITING.store(false, Ordering::Release); }
            false
        } else {
            self.write(record, sentence, evict)
        }
    }

    fn write(&self, record: SavedRecord, sentence: prepared_speech_disk::Sentence, evict: bool) -> bool {
        let present = || {
            self.library.books().is_ok_and(|books| books.iter().any(|book| book.id == self.book_id))
        };
        let result = if evict { self.files.write(&self.book_id, &record.digest, sentence, present) }
            else { self.files.write_without_eviction(&self.book_id, &record.digest, sentence, present) };
        let written = result.unwrap_or(false);
        if written { self.note_record(record); }
        written
    }
}

pub fn remove_saved_speech(book: &str) {
    #[cfg(all(feature = "experimental-preload-disk-cache", not(feature = "benchmark")))]
    if let Ok(path) = path_method(6) {
        if !path.is_empty() {
            prepared_speech_disk::Store::<prepared_speech_disk::Metadata>::new(std::path::Path::new(&path), 0).remove_book(book);
        }
    }
    let _ = book;
}
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[cfg(not(feature = "diagnostic-small-preload-cache"))]
const SENTENCE_CACHE_BUDGET: usize = 8 * 1024 * 1024;
#[cfg(feature = "diagnostic-small-preload-cache")]
const SENTENCE_CACHE_BUDGET: usize = 256 * 1024;
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
static SENTENCE_CACHE: Mutex<crate::sentence_cache::SentenceCache<SentenceCacheKey, CachedSentence>> =
    Mutex::new(crate::sentence_cache::SentenceCache::new(SENTENCE_CACHE_BUDGET));
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
fn valid_cached_audio(key: &SentenceCacheKey, pcm: &[f32], words: &[TimedWord], sentence: &str, source_offset: usize, warning: Option<&'static str>) -> bool {
    #[cfg(feature = "experimental-sky")]
    let rejected_sky = matches!(&key.input, SentenceCacheInput::Sky { aligner: Some(_), .. })
        && warning == Some(SKY_SENTENCE_WARNING);
    #[cfg(not(feature = "experimental-sky"))]
    let rejected_sky = false;
    let incomplete_leokani = matches!(&key.input, SentenceCacheInput::Leokani { .. })
        && warning == leokani_warning::message(false, true);
    if warning.is_some() && !rejected_sky && !incomplete_leokani { return false; }
    let unaligned = match &key.input {
        SentenceCacheInput::Phonon { aligner } => aligner.is_none(),
        SentenceCacheInput::Waveform { aligner, .. } => {
            // Model-timed voices have words without an aligner, except where
            // the sentence contains nothing they can pronounce.
            aligner.is_none() && (words.is_empty() || !key.voice.voice.model_word_timing())
                || reader_tts::paradee::is_nonverbal(sentence)
        }
        #[cfg(feature = "experimental-sky")]
        SentenceCacheInput::Sky { aligner, .. } => aligner.is_none() || rejected_sky,
        SentenceCacheInput::Leokani { .. } => incomplete_leokani && words.is_empty(),
    };
    crate::cache_timings::valid_for_cache(sentence, source_offset, pcm.len(), unaligned,
        words.iter().map(|w| (w.source.clone(), w.start, w.end))) && crate::cache_timings::valid_pcm(pcm)
}

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
fn cache_sentence(generation: u64, key: SentenceCacheKey, sample_rate: u32, pcm: &[f32], words: &[TimedWord], sentence: &str, source_offset: usize, alive: &AtomicBool, preload_focus: Option<&std::sync::atomic::AtomicUsize>, warning: Option<&'static str>, saved: Option<&PreparedDisk>) -> crate::sentence_cache::RoomInsert {
    use crate::sentence_cache::RoomInsert;
    if model_rate::validate(sample_rate).is_err() || !valid_cached_audio(&key, pcm, words, sentence, source_offset, warning) {
        return RoomInsert::Invalid;
    }
    let aligned = !words.is_empty() && words.iter().all(|word|
        word.timing_source == crate::highlight_transition::TimingSource::Alignment);
    let disk_record = saved.filter(|_| pcm.len() < 512 * 1024).map(|_| {
        SavedRecord::new(&key, PreparedDisk::key(&key, sample_rate, sentence, source_offset), pcm.len(), sample_rate, aligned)
    });
    let sentence_index = key.sentence;
    let save = |preloading| {
        let evict = preload_focus.is_none_or(|focus| sentence_index >= focus.load(Ordering::Relaxed));
        saved.zip(disk_record.as_ref()).is_some_and(|(saved, record)|
            saved.save(record.clone(), sample_rate, pcm, words, warning, preloading, evict))
    };
    let preserve_under_pressure = |outcome| {
        // Earlier sentences may spill into spare disk space, without
        // evicting records written by the forward pass.
        if preload_focus.is_some()
            && disk_record.is_some()
            && matches!(outcome, RoomInsert::Full | RoomInsert::Oversized { .. })
            && crate::cache_admission::admit(&SENTENCE_CACHE, alive, |cache| cache.generation() == generation) == Some(true)
            && save(true)
        {
            RoomInsert::Saved
        } else {
            outcome
        }
    };
    let key_bytes = match &key.input {
        SentenceCacheInput::Leokani { phonemes, provenance, .. } => provenance.as_ref().map_or(0, Vec::len)
            .checked_mul(std::mem::size_of::<reader_tts::leokani::WordMapping>())
            .and_then(|n| n.checked_add(phonemes.len())),
        SentenceCacheInput::Phonon { .. } | SentenceCacheInput::Waveform { .. } => Some(0),
        #[cfg(feature = "experimental-sky")]
        SentenceCacheInput::Sky { .. } => Some(0),
    };
    let metadata_cost = words.len().checked_mul(std::mem::size_of::<TimedWord>())
        .and_then(|n| key_bytes.and_then(|m| n.checked_add(m)))
        .and_then(|n| n.checked_add(16 * 1024));
    #[cfg(all(feature = "experimental-preload-disk-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    let mut disk_full = false;
    #[cfg(feature = "experimental-preload-disk-cache")]
    let disk_pcm = if preload_focus.is_some() {
        if let Some(spool) = PRELOAD_DISK.lock().ok().and_then(|owner| owner.clone()) {
            match spool.try_write(pcm, metadata_cost.unwrap_or(usize::MAX), alive, alive) {
                Ok(prefetch_stage::pcm_spool::TryWrite::Stored(slot)) => {
                    #[cfg(feature = "diagnostic-small-preload-disk")]
                    log::info!("preload_disk_admission chapter={} sentence={} tier=disk", key.chapter, key.sentence);
                    Some(Arc::new(slot))
                },
                Ok(prefetch_stage::pcm_spool::TryWrite::Full) => {
                    disk_full = true;
                    #[cfg(feature = "diagnostic-small-preload-disk")]
                    log::info!("preload_disk_admission chapter={} sentence={} tier=memory-fallback", key.chapter, key.sentence);
                    None
                },
                Ok(prefetch_stage::pcm_spool::TryWrite::Cancelled) => return RoomInsert::Stale,
                Err(error) => { log::warn!("Chapter audio spool unavailable: {error}"); None }
            }
        } else { None }
    } else { None };
    #[cfg(feature = "experimental-preload-disk-cache")]
    let stored_on_disk = disk_pcm.is_some();
    #[cfg(not(feature = "experimental-preload-disk-cache"))]
    let stored_on_disk = false;
    let cost = metadata_cost.and_then(|n| if stored_on_disk { Some(n) }
        else { pcm.len().checked_mul(std::mem::size_of::<f32>()).and_then(|m| n.checked_add(m)) });
    if cost.is_none_or(|cost| cost > SENTENCE_CACHE_BUDGET) {
        #[cfg(feature = "experimental-preload-disk-cache")]
        if disk_full { return preserve_under_pressure(RoomInsert::Full); }
        return preserve_under_pressure(RoomInsert::Oversized { frames: pcm.len() as u64, rate: sample_rate });
    }
    let outcome = crate::cache_admission::admit(&SENTENCE_CACHE, alive, |cache| {
        if cache.generation() != generation { return RoomInsert::Stale; }
        cache.retain(|key| key.book.strong_count() > 0);
        let value = CachedSentence { pcm: if stored_on_disk { Vec::new() } else { pcm.to_vec() }, words: words.to_vec(), sample_rate, aligned, warning,
            frames: pcm.len() as u64,
            #[cfg(feature = "experimental-preload-disk-cache")]
            disk_pcm };
        if let Some(focus) = preload_focus {
            crate::sentence_cache::insert_preload(cache, generation, key, value, cost.unwrap(), focus.load(Ordering::Relaxed))
        }
        else if cache.insert_if_current(generation, key, value, cost.unwrap()) { RoomInsert::Inserted }
        else { RoomInsert::Invalid }
    }).unwrap_or(RoomInsert::Invalid);
    if outcome == RoomInsert::Inserted && alive.load(Ordering::Acquire) {
        save(preload_focus.is_some());
    }
    preserve_under_pressure(outcome)
}

pub fn invalidate_sentence_cache() {
    #[cfg(all(feature = "experimental-preload-disk-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    {
        // Serialize spool replacement with generation invalidation. A writer
        // holding an old Arc is fenced by the cache generation; a new writer
        // cannot capture the old spool after the clear.
        if let Ok(mut owner) = PRELOAD_DISK.lock() {
            if let Ok(mut cache) = SENTENCE_CACHE.lock() { cache.clear(); }
            *owner = None;
        } else if let Ok(mut cache) = SENTENCE_CACHE.lock() { cache.clear(); }
    }
    #[cfg(all(not(feature = "experimental-preload-disk-cache"), feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    if let Ok(mut cache) = SENTENCE_CACHE.lock() { cache.clear(); }
}
#[derive(Default)]
pub struct TimelineState {
    pub words: Vec<TimedWord>,
    pub segments: Vec<Segment>,
    pub warning: Option<String>,
    pub sleep_warning: Option<&'static str>,
    pub voice_loading: Option<reader_tts::LoadStage>,
    pub allow_startup_buffer: bool,
    pub startup_buffer: Option<crate::playback_status::StartupBuffer>,
    /// Only set for a sentence-local, unpronounceable-text failure delivered
    /// to the output queue; model and device failures do not offer a skip.
    pub unpronounceable_sentence: Option<(usize, usize)>,
    pub queue: crate::queue_state::QueueState,
    pub completion: crate::sentence_completion::SentenceCompletion,
    /// Prefix successfully submitted to AudioTrack, not an audible position.
    pub submitted_frames: u64,
    #[cfg(feature = "experimental-chapter-sleep-gate")]
    chapter_silence: std::collections::BTreeMap<(usize, usize), usize>,
    pub output_submission: crate::output_ahead::SubmissionSnapshot,
    pub pace: crate::pace_estimate::PaceEstimate,
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    pub playback_durations: crate::pace_estimate::CachedDurations,
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    cache_voice: Option<Arc<VoiceKey>>,
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    cache_generation_speed: u32,
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    cache_alignment: Option<Option<Arc<model_cache::ModelKey>>>,
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    cache_disk: Option<PreparedDisk>,
    /// The voice and optional alignment identity are resolved together.
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    cache_identity_ready: bool,
}

/// The current session resolves Auto before assigning its voice cache key.
/// If it is not known yet (or the tracker is busy), callers must keep the
/// conservative behavior rather than guess which engine will be used.
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
pub fn session_uses_phonon(timeline: &Timeline) -> bool {
    timeline.try_lock().ok().and_then(|state| state.cache_voice.as_ref().map(|voice| voice.voice == Voice::Phonon))
        .unwrap_or(false)
}

/// Whether the session's voice times its own words, independent of the
/// alignment setting.
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
pub fn session_times_own_words(timeline: &Timeline) -> bool {
    timeline.try_lock().ok().and_then(|state| state.cache_voice.as_ref().map(|voice| voice.voice.model_word_timing()))
        .unwrap_or(false)
}

/// A cache inventory, not a promise that a later lookup will hit: frontend or
/// alignment inputs can change, and entries may be evicted at any time.
#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
#[derive(Debug, PartialEq, Eq)]
pub struct RetainedInventory {
    pub locations: std::collections::BTreeSet<(usize, usize)>,
    pub saved: std::collections::BTreeSet<(usize, usize)>,
    pub saved_aligned: std::collections::BTreeSet<(usize, usize)>,
    pub aligned: std::collections::BTreeSet<(usize, usize)>,
    pub untimed: std::collections::BTreeSet<(usize, usize)>,
    pub durations: crate::pace_estimate::CachedDurations,
}

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
fn classify_retained(cache: &crate::sentence_cache::SentenceCache<SentenceCacheKey, CachedSentence>,
    book: &Arc<Book>, voice: &Arc<VoiceKey>, include: impl FnMut(&SentenceCacheInput) -> bool) -> RetainedInventory {
    let mut durations = crate::pace_estimate::CachedDurations::default();
    let (locations, aligned, mut untimed) = crate::sentence_cache::retained_timing_classified(cache, book, voice, include,
        |location, value| {
            durations.record(location, value.frames, value.sample_rate);
            (!value.words.is_empty(), value.aligned)
        });
    if voice.voice.is_waveform() {
        // Silent EPUB separators have no spoken words that need timing.
        untimed.retain(|&(chapter, sentence)| {
            book.chapters.get(chapter).and_then(|chapter| chapter.sentences.get(sentence))
                .is_none_or(|sentence| !reader_tts::paradee::is_nonverbal(&sentence.text))
        });
    }
    RetainedInventory { locations, saved: Default::default(), saved_aligned: Default::default(), aligned, untimed, durations }
}

#[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
pub fn retained_sentences(timeline: &Timeline, book: &Arc<Book>) -> Option<RetainedInventory> {
    let (voice, generation_speed, alignment, disk, measured_durations) = {
        let mut state = timeline.lock().ok()?;
        if !state.cache_identity_ready { return None; }
        let TimelineState { playback_durations, queue, segments, .. } = &mut *state;
        if playback_durations.has_minimums() {
            for segment in segments.iter().rev() {
                let key = (segment.chapter, segment.sentence);
                if playback_durations.is_minimum(key) && queue.completion_eligible(key) {
                    // The latest delivered segment retains the sentence's
                    // absolute start, even after older chunks are pruned.
                    playback_durations.record(key, segment.end.saturating_sub(segment.sentence_start), segment.sample_rate);
                }
            }
        }
        (state.cache_voice.clone()?, state.cache_generation_speed, state.cache_alignment.clone(), state.cache_disk.clone(),
            state.playback_durations.clone())
    };
    let cache = SENTENCE_CACHE.lock().ok()?;
    let mut inventory = classify_retained(&cache, book, &voice, |input| match input {
        SentenceCacheInput::Leokani { speed_percent, .. } => *speed_percent == generation_speed,
        SentenceCacheInput::Phonon { aligner } => crate::sentence_cache::matches_alignment_key(
            alignment.as_ref().map(|key| key.as_deref()), aligner.as_ref()),
        SentenceCacheInput::Waveform { speed_percent, aligner } => *speed_percent == generation_speed
            && crate::sentence_cache::matches_alignment_key(alignment.as_ref().map(|key| key.as_deref()), aligner.as_ref()),
        #[cfg(feature = "experimental-sky")]
        SentenceCacheInput::Sky { speed_percent, aligner } => crate::sky_cache_policy::matches(
            generation_speed, alignment.as_ref().map(|key| key.as_deref()), *speed_percent, aligner.as_ref()),
    });
    drop(cache);
    if let Some(disk) = disk {
        disk.include_saved(&mut inventory, &voice, generation_speed, alignment.as_ref().map(|key| key.as_deref()));
    }
    inventory.durations.fill_missing_from(measured_durations);
    Some(inventory)
}
#[derive(Clone)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    /// First frame of this sentence, retained across streamed chunks and pruning.
    pub sentence_start: u64,
    pub sample_rate: u32,
    pub chapter: usize,
    pub sentence: usize,
    /// A warning applies only while this segment is presented, never when it
    /// was merely synthesized or queued ahead of playback.
    pub warning: Option<&'static str>,
}
const PHONON_ALIGNMENT_WARNING: &str = "Word highlighting is unavailable for this sentence.";
#[cfg(feature = "experimental-sky")]
const SKY_SENTENCE_WARNING: &str = "Word timing unavailable for this Sky sentence.";
pub type Timeline = Arc<Mutex<TimelineState>>;

#[cfg(feature = "benchmark-phonon-startup-align")]
fn startup_words(words: Option<&[reader_align::DisplayWordAlignment]>, chapter: usize,
    source_offset: usize, sentence: &str, frames: usize, rate: u32) -> Option<Vec<TimedWord>> {
    let words = words.filter(|words| !words.is_empty())?;
    let mut output = Vec::with_capacity(words.len());
    let mut previous = 0u64;
    for word in words {
        let a = (word.start_seconds * rate as f64).round();
        let b = (word.end_seconds * rate as f64).round();
        if !a.is_finite() || !b.is_finite() || a < 0. || b < 0.
            || a > u64::MAX as f64 || b > u64::MAX as f64
            || word.source.start >= word.source.end || word.source.end > sentence.len()
            || !sentence.is_char_boundary(word.source.start) || !sentence.is_char_boundary(word.source.end)
            || (a as u64) < previous || (b as u64) > frames as u64 || a >= b { return None; }
        previous = b as u64;
        output.push(TimedWord { chapter, start: a as u64, end: b as u64,
            source: source_offset.checked_add(word.source.start)?..source_offset.checked_add(word.source.end)?, timing_source: crate::highlight_transition::TimingSource::Alignment });
    }
    Some(output)
}

fn path_method(which: u8) -> Result<String, String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let result = env
            .call_static_method(
                &class,
                match which {
                    1 => jni::jni_str!("alignModelPath"),
                    2 => jni::jni_str!("leokaniPath"),
                    3 => jni::jni_str!("espeakPath"),
                    4 => jni::jni_str!("espeakDataPath"),
                    5 => jni::jni_str!("libraryPath"),
                    6 => jni::jni_str!("prefetchCachePath"),
                    #[cfg(feature = "experimental-sky")]
                    7 => jni::jni_str!("skyPath"),
                    8 => jni::jni_str!("paradeePath"),
                    _ => jni::jni_str!("modelPath"),
                },
                jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"),
                &[JValue::Object(&activity)],
            )
            .and_then(|v| v.l())
            .map_err(|e| e.to_string())?;
        Ok(bridge::get_string(env, &result))
    })
}
fn model_path() -> Result<String, String> {
    path_method(0)
}
fn align_model_path() -> Result<String, String> {
    path_method(1)
}
fn alignment_files_present(directory: &str) -> bool {
    let dir = std::path::Path::new(directory);
    ["model_int8.onnx", "vocab.json"].iter().all(|name| dir.join(name).is_file())
}
/// Whether Phonon, Leokani and Sky still have to be installed. The other voices come with the app.
pub fn missing_downloads() -> [bool; 3] {
    let missing = |directory: Result<String, String>, model: &str| directory
        .is_ok_and(|directory| !std::path::Path::new(&directory).join(model).is_file());
    [missing(path_method(0), "model.q8.gguf"), missing(path_method(2), "leokani-aligned.onnx"),
        #[cfg(feature = "experimental-sky")]
        missing(path_method(7), "onnx/decode.onnx"),
        #[cfg(not(feature = "experimental-sky"))]
        false]
}
pub fn word_timing_files_installed() -> bool {
    align_model_path().is_ok_and(|directory| alignment_files_present(&directory))
}
pub fn library_path() -> Result<String, String> {
    path_method(5)
}

#[cfg(feature = "reader-spooled-prefetch")]
fn prefetch_cache() -> Option<(String, usize)> {
    let path = path_method(6).ok().filter(|path| !path.is_empty())?;
    let bytes = bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("prefetchCacheBudget"),
            jni::jni_sig!("(Landroid/app/Activity;)J"), &[JValue::Object(&activity)])
            .and_then(|value| value.j()).map_err(|e| e.to_string())
    }).ok().and_then(|value| usize::try_from(value).ok())?;
    (bytes >= 4).then_some((path, bytes))
}

/// A failed bridge read is not an observed frame zero. Callers should skip
/// this sample and retain the last visible state until the next poll.
pub fn position_frames() -> Option<u64> {
    position_sample::from_bridge(bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(
            class,
            jni::jni_str!("positionFrames"),
            jni::jni_sig!("()J"),
            &[],
        )
        .and_then(|v| v.j())
        .map_err(|e| e.to_string())
    }))
}

pub fn submitted_frames_for_job(job: u64) -> Option<u64> {
    let job = i64::try_from(job).ok().filter(|job| *job > 0)?;
    position_sample::from_bridge(bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(class, jni::jni_str!("submittedFramesForJob"), jni::jni_sig!("(J)J"),
            &[JValue::Long(job)]).and_then(|value| value.j()).map_err(|error| error.to_string())
    }))
}
#[cfg(any(feature = "benchmark-active-clock", feature = "reader-active-sleep"))]
fn active_millis_for_job(job: u64) -> Option<u64> {
    let job = i64::try_from(job).ok().filter(|job| *job > 0)?;
    position_sample::from_bridge(bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.NarratorPlaybackService")?;
        env.call_static_method(&class, jni::jni_str!("activeMillisForJob"), jni::jni_sig!("(J)J"),
            &[JValue::Long(job)])
            .and_then(|value| value.j()).map_err(|error| error.to_string())
    }))
}

pub fn position_frames_for_job(job: u64) -> Option<u64> {
    let job = i64::try_from(job).ok().filter(|job| *job > 0)?;
    position_sample::from_bridge(bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(
            class,
            jni::jni_str!("positionFramesForJob"),
            jni::jni_sig!("(J)J"),
            &[JValue::Long(job)],
        )
        .and_then(|v| v.j())
        .map_err(|e| e.to_string())
    }))
}

pub fn ui_positions_for_job(job: u64) -> Option<(u64, u64)> {
    let job = i64::try_from(job).ok().filter(|job| *job > 0)?;
    let positions = bridge::with_env(|env| {
        let class = cached_audio_class()?;
        let object = env.call_static_method(class, jni::jni_str!("uiPositionsForJob"),
            jni::jni_sig!("(J)[J"), &[JValue::Long(job)])
            .and_then(|value| value.l()).map_err(|error| error.to_string())?;
        if object.is_null() { return Ok(None); }
        let array = env.cast_local::<jni::objects::JLongArray>(object).map_err(|error| error.to_string())?;
        let mut positions = [0; 2];
        array.get_region(env, 0, &mut positions).map_err(|error| error.to_string())?;
        Ok(Some(positions))
    }).ok().flatten()?;
    let [confirmed, visual] = positions;
    Some((confirmed.try_into().ok()?, visual.try_into().ok()?))
}

fn start(rate: u32, job: u64) -> Result<(), String> {
    bridge::with_env(|env| {
        let class = cached_audio_class()?;
        let ok = env
            .call_static_method(
                class,
                jni::jni_str!("startForJob"),
                jni::jni_sig!("(IJ)Z"),
                &[JValue::Int(rate as i32), JValue::Long(job as i64)],
            )
            .and_then(|v| v.z())
            .map_err(|e| e.to_string())?;
        if ok {
            Ok(())
        } else {
            Err("Android audio output or focus unavailable".into())
        }
    })
}
fn write(samples: &[f32]) -> Result<bool, String> {
    bridge::with_env(|env| {
        let class = cached_audio_class()?;
        let data = env
            .new_float_array(samples.len())
            .map_err(|e| e.to_string())?;
        data.set_region(env, 0, samples)
            .map_err(|e| e.to_string())?;
        env.call_static_method(
            class,
            jni::jni_str!("write"),
            jni::jni_sig!("([F)Z"),
            &[JValue::Object(&data)],
        )
        .and_then(|v| v.z())
        .map_err(|e| e.to_string())
    })
}
#[cfg(any(feature = "benchmark", feature = "diagnostic-preload-timing"))]
fn underrun_count() -> Option<i32> {
    bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(class, jni::jni_str!("underrunCount"), jni::jni_sig!("()I"), &[])
            .and_then(|value| value.i())
            .map_err(|e| e.to_string())
    }).ok().filter(|value| *value >= 0)
}
/// Reserve a cancellable installation before the background worker is queued.
pub fn begin_install(bundled_sky: bool) -> Result<(), String> {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.ModelInstaller")?;
        let started = env.call_static_method(&class, jni::jni_str!("beginInstall"),
            jni::jni_sig!("(Z)Z"), &[JValue::Bool(bundled_sky)]).and_then(|v| v.z()).map_err(|e| e.to_string())?;
        if started { Ok(()) } else { Err("Another model install is already in progress.".into()) }
    })
}
/// Snapshot for the current installation. Network downloads report the
/// current file, while bundled Sky reports the combined copy progress.
pub fn install_progress() -> Option<crate::install_progress::InstallProgress> {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.ModelInstaller")?;
        let value = env.call_static_method(&class, jni::jni_str!("installProgressSnapshot"),
            jni::jni_sig!("()Ljava/lang/String;"), &[])
            .and_then(|v| v.l()).map_err(|e| e.to_string())?;
        if value.is_null() { return Ok(None); }
        Ok(crate::install_progress::parse(&bridge::get_string(env, &value)))
    }).ok().flatten()
}
/// Download model assets on the calling worker thread; UI supplies explicit consent.
pub fn install_models(leokani: bool, accepted: bool, sky: bool, aligner_only: bool) -> Result<(), String> {
    let result = bridge::with_env(|env| {
            let activity = bridge::activity(env)?;
            let class = bridge::find_app_class(env, "dev.gpui.mobile.ModelInstaller")?;
            let result = if aligner_only {
                env.call_static_method(&class, jni::jni_str!("installPreparedAligner"),
                    jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"), &[JValue::Object(&activity)])
            } else if sky {
                env.call_static_method(&class, jni::jni_str!("installPreparedSky"),
                    jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"), &[JValue::Object(&activity)])
            } else if leokani {
                env.call_static_method(
                    &class,
                    jni::jni_str!("installPreparedLeokani"),
                    jni::jni_sig!("(Landroid/app/Activity;Z)Ljava/lang/String;"),
                    &[JValue::Object(&activity), JValue::Bool(accepted)],
                )
            } else {
                env.call_static_method(
                    &class,
                    jni::jni_str!("installPreparedPhonon"),
                    jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"),
                    &[JValue::Object(&activity)],
                )
            };
            let object = result.and_then(|v| v.l()).map_err(|e| e.to_string())?;
            if object.is_null() {
                Ok(Ok(()))
            } else {
                Ok(Err(bridge::get_string(env, &object)))
            }
        });
    // The Java operation normally releases the reservation itself. If JNI
    // failed before it could enter that operation, release it here as well.
    if result.is_err() {
        let _ = bridge::with_env(|env| {
            let class = bridge::find_app_class(env, "dev.gpui.mobile.ModelInstaller")?;
            env.call_static_method(&class, jni::jni_str!("abandonInstall"), jni::jni_sig!("()V"), &[])
                .map_err(|e| e.to_string())?;
            Ok(())
        });
    }
    result?
}
pub fn cancel_install() {
    PROBE_CANCEL.store(true, Ordering::Release);
    let _ = bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.ModelInstaller")?;
        env.call_static_method(&class, jni::jni_str!("cancel"), jni::jni_sig!("()V"), &[])
            .map_err(|e| e.to_string())?;
        Ok(())
    });
}

static PROBE_CANCEL: AtomicBool = AtomicBool::new(false);
static PROBE_RUNNING: AtomicBool = AtomicBool::new(false);
static PROBE_GATE: Mutex<()> = Mutex::new(());
fn device_fingerprint() -> Result<String, String> {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        let value = env
            .call_static_method(
                &class,
                jni::jni_str!("deviceFingerprint"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )
            .and_then(|v| v.l())
            .map_err(|e| e.to_string())?;
        Ok(bridge::get_string(env, &value))
    })
}
fn probe_priority(low: bool) {
    let _ = bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(
            &class,
            jni::jni_str!("probeThreadPriority"),
            jni::jni_sig!("(Z)V"),
            &[JValue::Bool(low)],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    });
}
fn cached_probe(path: &str, align_path: &str, root: &str) -> Option<reader_tts::selection::PhononProbe> {
    let data: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::path::Path::new(root).join("phonon-probe.json")).ok()?,
    )
    .ok()?;
    let files = probe_key::inspect(std::path::Path::new(path), std::path::Path::new(align_path))?;
    if data["version"].as_u64()? != probe_key::VERSION
        || data["device"].as_str()? != device_fingerprint().ok()?
        || data["files"] != serde_json::json!(files)
    {
        return None;
    }
    Some(reader_tts::selection::PhononProbe {
        real_time_factor: data["rtf"].as_f64()?,
        playback_speed: 1.0,
    })
}
/// Measure warmed full-sentence synthesis and CTC on an idle, low-priority
/// thread. New playback cancels the measurement; model load and an active
/// alignment call are synchronous and cannot be preempted.
pub fn probe_phonon_idle() -> Result<(), String> {
    if paradee_installed(&path_method(8)?) || paradee_bundled()? {
        return Ok(());
    }
    if PROBE_RUNNING.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            PROBE_RUNNING.store(false, Ordering::Release);
            probe_priority(false)
        }
    }
    let _guard = Guard;
    probe_priority(true);
    {
        let _gate = PROBE_GATE.lock().map_err(|_| "probe state unavailable")?;
        if active()
            .lock()
            .map_err(|_| "playback state unavailable")?
            .values()
            .any(|job| job.alive.load(Ordering::Acquire))
        {
            return Ok(());
        }
        PROBE_CANCEL.store(false, Ordering::Release);
    }
    let path = model_path()?;
    let align_path = align_model_path()?;
    let root = library_path()?;
    let Some(files) = probe_key::inspect(std::path::Path::new(&path), std::path::Path::new(&align_path)) else {
        return Ok(());
    };
    if cached_probe(&path, &align_path, &root).is_some() {
        return Ok(());
    }
    let engine = reader_tts::Phonon::load(&path).map_err(|e| e.to_string())?;
    if PROBE_CANCEL.load(Ordering::Acquire) {
        return Ok(());
    }
    if engine.sample_rate() != 24_000 {
        return Err("Phonon probe requires 24 kHz output for alignment".into());
    }
    let phrase = "The quiet morning light crossed the room, and the story continued.";
    let words = reader_tts::transcript::normalize_with_source_ranges(phrase)
        .map_err(|e| e.to_string())?.into_iter()
        .map(|word| reader_align::SpokenWord { spoken: word.spoken, source: word.source })
        .collect::<Vec<_>>();
    let align_dir = std::path::Path::new(&align_path);
    let mut aligner = reader_align::Wav2VecAligner::load(align_dir.join("model_int8.onnx"), align_dir.join("vocab.json"))
        .map_err(|e| e.to_string())?;
    if PROBE_CANCEL.load(Ordering::Acquire) { return Ok(()); }
    let mut pcm = Vec::new();
    let mut too_long = false;
    engine
        .stream(phrase, |chunk| {
            if PROBE_CANCEL.load(Ordering::Acquire) { return false; }
            if pcm.len().checked_add(chunk.len()).is_none_or(|n| n > 24_000 * 20) { too_long = true; return false; }
            pcm.extend_from_slice(chunk);
            true
        })
        .map_err(|e| e.to_string())?;
    if PROBE_CANCEL.load(Ordering::Acquire) || too_long || pcm.is_empty() {
        return Ok(());
    }
    let warmed = aligner.align_24khz(&pcm, &words).and_then(|words| reader_align::merge_display_intervals(&words))
        .map_err(|e| e.to_string())?;
    if warmed.is_empty() || PROBE_CANCEL.load(Ordering::Acquire) { return Ok(()); }
    pcm.clear();
    let start = std::time::Instant::now();
    engine
        .stream(phrase, |chunk| {
            if PROBE_CANCEL.load(Ordering::Acquire) { return false; }
            if pcm.len().checked_add(chunk.len()).is_none_or(|n| n > 24_000 * 20) { too_long = true; return false; }
            pcm.extend_from_slice(chunk);
            true
        })
        .map_err(|e| e.to_string())?;
    if PROBE_CANCEL.load(Ordering::Acquire) || too_long || pcm.is_empty() {
        return Ok(());
    }
    let aligned = aligner.align_24khz(&pcm, &words).and_then(|words| reader_align::merge_display_intervals(&words))
        .map_err(|e| e.to_string())?;
    if aligned.is_empty() || PROBE_CANCEL.load(Ordering::Acquire) { return Ok(()); }
    let Some(rtf) = probe_key::real_time_factor(start.elapsed().as_secs_f64(), pcm.len(), engine.sample_rate()) else { return Ok(()); };
    let payload = serde_json::json!({"version":probe_key::VERSION,"device":device_fingerprint()?,"files":files,"rtf":rtf});
    let dest = std::path::Path::new(&root).join("phonon-probe.json");
    let temp = dest.with_extension("tmp");
    // Playback and publication share this gate. A new session cancels the
    // probe before the cache can be committed; replaced assets also invalidate it.
    let _gate = PROBE_GATE.lock().map_err(|_| "probe state unavailable")?;
    if PROBE_CANCEL.load(Ordering::Acquire)
        || probe_key::inspect(std::path::Path::new(&path), std::path::Path::new(&align_path)) != Some(files) {
        return Ok(());
    }
    std::fs::write(
        &temp,
        serde_json::to_vec(&payload).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::rename(temp, dest).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn paused() -> Option<bool> {
    position_sample::pause_from_bridge(bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(class, jni::jni_str!("isPaused"), jni::jni_sig!("()Z"), &[])
            .and_then(|v| v.z())
            .map_err(|e| e.to_string())
    }))
}
/// Honour the current Android animator setting. A missing bridge or JNI error
/// falls back to an immediately visible static highlight.
pub fn highlight_animations_enabled() -> bool {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(
            &class,
            jni::jni_str!("highlightAnimationsEnabled"),
            jni::jni_sig!("()Z"),
            &[],
        )
        .and_then(|v| v.z())
        .map_err(|e| e.to_string())
    })
    .unwrap_or(false)
}
/// Generate a bounded JPEG using Android's downsampling decoder. Call off the
/// UI and playback threads; malformed or oversized covers fall back to none.
pub fn cover_thumbnail(data_url: &str) -> Option<Vec<u8>> {
    if data_url.len() > 8 * 1024 * 1024 { return None; }
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        let input = env.new_string(data_url).map_err(|error| error.to_string())?;
        let object = env.call_static_method(&class, jni::jni_str!("coverThumbnail"),
            jni::jni_sig!("(Ljava/lang/String;)[B"), &[JValue::Object(&input)])
            .and_then(|value| value.l()).map_err(|error| error.to_string())?;
        if object.is_null() { return Ok(None); }
        let array = env.cast_local::<jni::objects::JByteArray>(object).map_err(|error| error.to_string())?;
        env.convert_byte_array(array).map(Some).map_err(|error| error.to_string())
    }).ok().flatten()
}
/// Stream an EPUB cover to an app-private temporary file for Android's
/// downsampling decoder; the file is removed on every normal exit path.
pub fn epub_cover_thumbnail(library: &Library, id: &str) -> Option<Vec<u8>> {
    let path = bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let result = env.call_static_method(&class, jni::jni_str!("createCoverTemp"),
            jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"), &[JValue::Object(&activity)])
            .and_then(|value| value.l()).map_err(|error| error.to_string())?;
        Ok(bridge::get_string(env, &result))
    }).ok().filter(|path| !path.is_empty())?;
    struct TempFile(String);
    impl Drop for TempFile { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }
    let temp = TempFile(path);
    let book = library.open_book_for_background_read(id).ok()?;
    let mut output = std::fs::OpenOptions::new().write(true).truncate(true).open(&temp.0).ok()?;
    if !reader_epub::copy_cover_from_reader(book, &mut output).ok()? { return None; }
    use std::io::Write;
    output.flush().ok()?;
    drop(output);
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        let path = env.new_string(&temp.0).map_err(|error| error.to_string())?;
        let object = env.call_static_method(&class, jni::jni_str!("coverThumbnailFile"),
            jni::jni_sig!("(Ljava/lang/String;)[B"), &[JValue::Object(&path)])
            .and_then(|value| value.l()).map_err(|error| error.to_string())?;
        if object.is_null() { return Ok(None); }
        let array = env.cast_local::<jni::objects::JByteArray>(object).map_err(|error| error.to_string())?;
        env.convert_byte_array(array).map(Some).map_err(|error| error.to_string())
    }).ok().flatten()
}
pub fn request_playback(job: u64, play: bool) -> Option<u64> {
    if job == 0 || job > i64::MAX as u64 { return None; }
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.NarratorPlaybackService")?;
        env.call_static_method(
            &class,
            jni::jni_str!("requestPlayback"),
            jni::jni_sig!("(JZ)J"),
            &[JValue::Long(job as i64), JValue::Bool(play)],
        )
        .and_then(|v| v.j())
        .map_err(|e| e.to_string())
    })
    .ok().and_then(|id| u64::try_from(id).ok()).filter(|id| *id > 0)
}

/// Read before `paused()`: observing the acknowledgement first prevents a
/// pre-command pause sample from being paired with a post-command sequence.
pub fn applied_playback_command() -> Option<u64> {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.NarratorPlaybackService")?;
        env.call_static_method(&class, jni::jni_str!("appliedPlaybackCommand"), jni::jni_sig!("()J"), &[])
            .and_then(|v| v.j()).map_err(|e| e.to_string())
    }).ok().and_then(|id| u64::try_from(id).ok())
}

fn request_pause_for_job(job: u64, revision: u64) -> bool {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.NarratorPlaybackService")?;
        env.call_static_method(
            &class,
            jni::jni_str!("requestPauseForJob"),
            jni::jni_sig!("(JJ)Z"),
            &[JValue::Long(job as i64), JValue::Long(revision as i64)],
        )
        .and_then(|v| v.z())
        .map_err(|e| e.to_string())
    })
    .unwrap_or(false)
}

#[path = "sleep_control.rs"]
mod sleep_control;
#[cfg(feature = "experimental-chapter-sleep-gate")]
#[path = "chapter_sleep_runtime.rs"]
mod chapter_sleep_runtime;
pub use sleep_control::SleepPreset;
use sleep_control::SleepState;
static SLEEP: OnceLock<Mutex<SleepState>> = OnceLock::new();
fn sleep_state() -> &'static Mutex<SleepState> {
    SLEEP.get_or_init(|| Mutex::new(SleepState::default()))
}
pub fn sleep_preset() -> SleepPreset {
    sleep_state()
        .lock()
        .map(|s| s.preset)
        .unwrap_or(SleepPreset::Off)
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SleepDisplaySnapshot {
    pub preset: SleepPreset,
    pub remaining_seconds: Option<u64>,
    pub revision: u64,
}

/// A snapshot from the timer's last qualified clock sample. No platform call
/// is made here; paused and stopped timers retain their last remaining value.
pub fn sleep_display_snapshot() -> Option<SleepDisplaySnapshot> {
    let state = sleep_state().lock().ok()?;
    #[cfg(feature = "reader-active-sleep")]
    let remaining = state.active.remaining().map(|duration| {
        duration.as_secs().saturating_add(u64::from(duration.subsec_nanos() != 0))
    });
    #[cfg(not(feature = "reader-active-sleep"))]
    let remaining = None;
    Some(SleepDisplaySnapshot { preset: state.preset, remaining_seconds: remaining, revision: state.revision })
}
fn update_sleep_revision(revision: u64) -> Result<(), String> {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.NarratorPlaybackService")?;
        env.call_static_method(&class, jni::jni_str!("setSleepRevision"), jni::jni_sig!("(J)V"),
            &[JValue::Long(revision as i64)]).map_err(|error| error.to_string())?;
        Ok(())
    })
}

#[cfg(feature = "reader-active-sleep")]
fn active_sleep_preset(preset: SleepPreset) -> crate::active_sleep_control::Preset {
    use crate::active_sleep_control::Preset;
    match preset {
        SleepPreset::Off => Preset::Off, SleepPreset::Minutes5 => Preset::Minutes5,
        SleepPreset::Minutes10 => Preset::Minutes10, SleepPreset::Minutes15 => Preset::Minutes15,
        SleepPreset::Minutes30 => Preset::Minutes30, SleepPreset::Minutes45 => Preset::Minutes45,
        SleepPreset::Minutes60 => Preset::Minutes60, SleepPreset::Chapter => Preset::Chapter,
    }
}

#[cfg(feature = "reader-active-sleep")]
fn sleep_test_durations() -> (std::time::Duration, std::time::Duration) {
    if cfg!(feature = "benchmark-short-sleep") {
        (std::time::Duration::from_secs(5), std::time::Duration::from_secs(10))
    } else { (std::time::Duration::from_secs(900), std::time::Duration::from_secs(1800)) }
}

pub fn set_sleep_preset_while_stopped(preset: SleepPreset, chapter: usize) -> Result<(), String> {
    #[cfg(feature = "reader-active-sleep")]
    {
        let mut state = sleep_state().lock().map_err(|_| "Sleep timer unavailable".to_string())?;
        let (fifteen, thirty) = sleep_test_durations();
        let result = state.active.arm_stopped(active_sleep_preset(preset), chapter, fifteen, thirty, update_sleep_revision);
        state.revision = state.active.revision;
        state.preset = if result.is_ok() { preset } else { SleepPreset::Off };
        result
    }
    #[cfg(not(feature = "reader-active-sleep"))]
    { let _ = (preset, chapter); Err("Start playback to set a sleep timer in this build.".into()) }
}

pub fn set_sleep_preset(preset: SleepPreset, chapter: usize, active_job: &AtomicU64, timeline: &Timeline) -> Result<(), String> {
    #[cfg(not(feature = "experimental-chapter-sleep-gate"))]
    let _ = timeline;
    #[cfg(not(feature = "reader-active-sleep"))]
    {
        let _ = active_job;
        let mut state = sleep_state().lock().map_err(|_| "Sleep timer unavailable".to_string())?;
        state.set(preset, chapter, update_sleep_revision)
    }
    #[cfg(feature = "reader-active-sleep")]
    {
        use crate::active_sleep_control::Preset;
        if preset == SleepPreset::Off {
            let mut state = sleep_state().lock().map_err(|_| "Sleep timer unavailable".to_string())?;
            let result = state.active.cancel(update_sleep_revision);
            state.revision = state.active.revision; state.preset = SleepPreset::Off;
            return result;
        }
        let selected = active_sleep_preset(preset);
        let (fifteen, thirty) = sleep_test_durations();
        let (identity, job) = {
            let mut state = sleep_state().lock().map_err(|_| "Sleep timer unavailable".to_string())?;
            let Some(identity) = state.active.identity() else {
                let result = state.active.arm_starting(selected, chapter, fifteen, thirty, update_sleep_revision);
                state.revision = state.active.revision;
                if result.is_ok() { state.preset = preset; }
                else if state.active.preset == Some(Preset::Off) { state.preset = SleepPreset::Off; }
                return result;
            };
            (identity, active_job.load(Ordering::Acquire))
        };
        // Sample outside the timer lock; the adapter rechecks epoch and job.
        if identity.1 != job { return Err("Playback is starting; try again shortly.".into()); }
        // Use the same confirmed clock as the chapter track before checking
        // for an accepted successor at the boundary.
        #[cfg(feature = "experimental-chapter-sleep-gate")]
        let mut chapter = if preset == SleepPreset::Chapter {
            position_frames_for_job(job).and_then(|frame| {
                let timeline = timeline.try_lock().ok()?;
                crate::timeline_sample::at_presented_frame(&timeline.segments, frame,
                    |segment| segment.start, |segment| segment.end).map(|segment| segment.chapter)
            }).unwrap_or(chapter)
        } else { chapter };
        let ms = active_millis_for_job(job).ok_or("Playback is starting; try again shortly.")?;
        let mut state = sleep_state().lock().map_err(|_| "Sleep timer unavailable".to_string())?;
        #[cfg(feature = "experimental-chapter-sleep-gate")]
        if preset == SleepPreset::Chapter {
            loop {
                chapter = state.boundary_admission.current_chapter(job, chapter);
                state = chapter_sleep_runtime::wait_for_prefix(state, job, chapter)?;
                if state.boundary_admission.current_chapter(job, chapter) == chapter { break; }
            }
            if state.active.identity() == Some(identity) && state.boundary_admission.is_late(identity.1, chapter) {
                return Err("The next chapter is already buffered; set the chapter timer earlier.".into());
            }
        }
        let result = state.active.set_with_durations(selected, identity.0, job, ms, chapter,
            fifteen, thirty, update_sleep_revision);
        state.revision = state.active.revision;
        state.preset = match state.active.preset.unwrap_or(Preset::Off) {
            Preset::Off => SleepPreset::Off, Preset::Minutes5 => SleepPreset::Minutes5,
            Preset::Minutes10 => SleepPreset::Minutes10, Preset::Minutes15 => SleepPreset::Minutes15,
            Preset::Minutes30 => SleepPreset::Minutes30, Preset::Minutes45 => SleepPreset::Minutes45,
            Preset::Minutes60 => SleepPreset::Minutes60, Preset::Chapter => SleepPreset::Chapter,
        };
        result
    }
}
fn interrupt_output() {
    let _ = bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(
            &class,
            jni::jni_str!("interrupt"),
            jni::jni_sig!("()V"),
            &[],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    });
}

/// Invalidate tracker callbacks and cancel any timer for a normal stop.
pub fn interrupt() {
    if let Ok(mut state) = sleep_state().lock() {
        state.timer.stop();
        #[cfg(feature = "reader-active-sleep")]
        state.active.stop();
        state.preset = SleepPreset::Off;
    }
    signal_cancelled_jobs();
    interrupt_output();
}

/// Cancel the current output while carrying any remaining timer into a new
/// frame epoch. The old job is canceled while the timer lock is held, so an
/// old tracker cannot consume a frame from the replacement output.
/// Direct chapter selection retargets an armed chapter timer. Sentence
/// stepping retains the chapter boundary policy.
/// Returns true if the timer reached its deadline at the handoff.
pub fn interrupt_for_navigation(alive: &AtomicBool, chapter: usize, follow_chapter_selection: bool) -> Result<bool, String> {
    // This diagnostic path samples the job-qualified active clock before
    // taking the timer lock. It does not read AudioTrack; the identity and
    // monotonic value are rechecked by the adapter after the sample returns.
    #[cfg(feature = "reader-active-sleep")]
    let clock_sample = if alive.load(Ordering::Acquire) {
        let identity = sleep_state().lock().ok().and_then(|state| {
            (state.preset != SleepPreset::Off).then(|| state.active.identity()).flatten()
        });
        identity.and_then(|(epoch, job)| active_millis_for_job(job).map(|ms| (epoch, job, ms)))
    } else { None };
    let expired = {
        let mut state = sleep_state()
            .lock()
            .map_err(|_| "Sleep timer unavailable".to_string())?;
        // A second selection before playback starts is already based at zero;
        // reading the old AudioTrack again would subtract the same audio twice.
        let old_frame = state.timer.latest_frame();
        alive.store(false, Ordering::Release);
        #[cfg(not(feature = "reader-active-sleep"))]
        if follow_chapter_selection && state.preset == SleepPreset::Chapter {
            state.timer.at_chapter_end(chapter);
        }
        let legacy_expired = state.timer.handoff(old_frame, chapter);
        #[cfg(feature = "reader-active-sleep")]
        let expired = state.active.handoff_sampled(chapter, clock_sample, follow_chapter_selection)
            .map_err(str::to_owned)?;
        #[cfg(not(feature = "reader-active-sleep"))]
        let expired = legacy_expired;
        #[cfg(feature = "reader-active-sleep")]
        let _ = legacy_expired;
        if expired {
            state.preset = SleepPreset::Off;
        }
        expired
    };
    signal_cancelled_jobs();
    interrupt_output();
    Ok(expired)
}

/// Called on the UI thread before spawning a playback job. A pending timer is
/// already based at frame zero; ordinary fresh starts clear any stale timer.
pub fn begin_sleep_session(chapter: usize) -> u64 {
    if let Ok(mut state) = sleep_state().lock() {
        #[cfg(not(feature = "reader-active-sleep"))]
        if !state.timer.is_pending() { state.preset = SleepPreset::Off; }
        #[cfg(feature = "reader-active-sleep")]
        {
            if !state.active.is_pending() { state.preset = SleepPreset::Off; }
            state.active_epoch = state.active.begin(chapter);
        }
        #[cfg(not(feature = "reader-active-sleep"))]
        let _ = chapter;
        state.timer.begin()
    } else {
        0
    }
}

pub fn finish_sleep_session(epoch: u64) {
    if let Ok(mut state) = sleep_state().lock() {
        if state.timer.finish(epoch) {
            #[cfg(feature = "reader-active-sleep")]
            { let active_epoch = state.active_epoch; state.active.finish(active_epoch); }
            state.preset = SleepPreset::Off;
        }
    }
}

/// The diagnostic elapsed timer must tick during model loading and when the
/// output position is unavailable. JNI sampling occurs outside the timer lock;
/// the adapter rechecks job and epoch after it returns.
#[cfg(feature = "reader-active-sleep")]
fn active_sleep_sample_needed(job: u64, sleep_epoch: u64) -> bool {
    sleep_state().lock().ok().is_some_and(|state| {
        state.timer.is_current(sleep_epoch) && state.preset != SleepPreset::Off
            && state.active.identity().is_some_and(|(_, active_job)| active_job == job)
    })
}

#[cfg(feature = "reader-active-sleep")]
fn poll_active_sleep(job: u64, sleep_epoch: u64, alive: &AtomicBool) {
    let sample = active_sleep_sample_needed(job, sleep_epoch).then(|| active_millis_for_job(job)).flatten();
    let _ = sleep_state().lock().ok().and_then(|mut state| {
        state.poll_active(sleep_epoch, job, sample, None, alive.load(Ordering::Acquire))
    });
    retry_active_sleep_pause(job, sleep_epoch, alive);
}

/// Retry a posted or failed pause until output reports paused, the timer is
/// cancelled/re-armed, or this job ends. Never hold the timer lock across JNI.
#[cfg(feature = "reader-active-sleep")]
fn retry_active_sleep_pause(job: u64, sleep_epoch: u64, alive: &AtomicBool) {
    let revision = sleep_state().lock().ok().and_then(|mut state| {
        if !alive.load(Ordering::Acquire) || !state.timer.is_current(sleep_epoch) { return None; }
        let active_epoch = state.active_epoch;
        state.active.claim_pause_attempt(active_epoch, job, std::time::Instant::now())
    });
    if revision.is_some_and(|revision| !request_pause_for_job(job, revision)) {
        log::warn!("Sleep timer could not pause the playback service");
    }
}

/// Accept only samples captured by the current, still-live playback watcher.
/// This runs on a background executor; UI actions use the cached frame.
pub fn observe_sleep_frame(epoch: u64, alive: &AtomicBool, frame: u64) {
    if let Ok(mut state) = sleep_state().lock() {
        if alive.load(Ordering::Acquire) {
            state.timer.observe(epoch, frame);
        }
    }
}
fn stop(finish: bool) -> Result<(), String> {
    bridge::with_env(|env| {
        let class = cached_audio_class()?;
        if finish {
            let complete = env.call_static_method(class, jni::jni_str!("finish"), jni::jni_sig!("()Z"), &[])
                .and_then(|value| value.z()).map_err(|e| e.to_string())?;
            if !complete { return Err("Audio output did not finish draining".into()); }
        } else {
            env.call_static_method(class, jni::jni_str!("stop"), jni::jni_sig!("()V"), &[])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Auto,
    Phonon,
    Leokani,
    Paradee,
    ParadeeSpeaker(reader_tts::paradee::Speaker),
    Kale(reader_tts::kale::Speaker),
    Mesm(reader_tts::mesm::Speaker),
    #[cfg(feature = "experimental-sky")]
    Sky,
}
impl Voice {
    pub fn with_paradee_speaker(speaker: reader_tts::paradee::Speaker) -> Self {
        if speaker == reader_tts::paradee::DEFAULT_SPEAKER { Self::Paradee }
        else { Self::ParadeeSpeaker(speaker) }
    }

    pub fn paradee_speaker(self) -> Option<reader_tts::paradee::Speaker> {
        match self {
            Self::Paradee => Some(reader_tts::paradee::DEFAULT_SPEAKER),
            Self::ParadeeSpeaker(speaker) => Some(speaker),
            _ => None,
        }
    }

    fn is_waveform(self) -> bool {
        self.paradee_speaker().is_some() || matches!(self, Self::Kale(_) | Self::Mesm(_))
    }

    /// Voices whose speech does not depend on the generation-speed setting.
    pub fn fixed_generation_speed(self) -> bool {
        matches!(self, Self::Phonon)
    }

    /// Voices that place words from the durations their model predicts. They
    /// never need the word-timing model or its setting.
    pub fn model_word_timing(self) -> bool {
        self == Self::Leokani || matches!(self, Self::Mesm(_)) || self.paradee_speaker().is_some()
    }

    fn forced_alignment(self) -> bool {
        match self {
            Self::Phonon | Self::Kale(_) => true,
            #[cfg(feature = "experimental-sky")]
            Self::Sky => true,
            _ => false,
        }
    }

    pub fn from_setting(value: &str) -> Self {
        match value {
            "phonon" => Self::Phonon,
            "leokani" => Self::Leokani,
            "paradee" => Self::Paradee,
            // Chotu was the voice before mesm-tts replaced it.
            "mesm" | "chotu" => Self::Mesm(reader_tts::mesm::DEFAULT_SPEAKER),
            #[cfg(feature = "experimental-sky")]
            "sky" => Self::Sky,
            _ => {
                if let Some(id) = value.strip_prefix("mesm:").or_else(|| value.strip_prefix("chotu:")) {
                    return Self::Mesm(reader_tts::mesm::Speaker::from_id(id).unwrap_or(reader_tts::mesm::DEFAULT_SPEAKER));
                }
                if let Some(id) = value.strip_prefix("paradee:") {
                    return reader_tts::paradee::SPEAKERS.iter().copied()
                        .find(|speaker| speaker.id == id).map_or(Self::Paradee, Self::with_paradee_speaker);
                }
                if let Some(id) = value.strip_prefix("kale:") {
                    return Self::Kale(reader_tts::kale::SPEAKERS.iter().copied()
                        .find(|speaker| speaker.id == id).unwrap_or(reader_tts::kale::DEFAULT_SPEAKER));
                }
                Self::Auto
            }
        }
    }

    fn setting(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Auto => "auto".into(),
            Self::Phonon => "phonon".into(),
            Self::Leokani => "leokani".into(),
            Self::Paradee => "paradee".into(),
            Self::ParadeeSpeaker(speaker) => format!("paradee:{}", speaker.id).into(),
            Self::Kale(speaker) => format!("kale:{}", speaker.id).into(),
            Self::Mesm(speaker) => format!("mesm:{}", speaker.id).into(),
            #[cfg(feature = "experimental-sky")]
            Self::Sky => "sky".into(),
        }
    }
}

/// Playback speed as an integer percentage; unsupported stored values fall back to 100.
pub fn playback_speed() -> u32 {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("playbackSpeed"),
            jni::jni_sig!("(Landroid/app/Activity;)I"), &[JValue::Object(&activity)])
            .and_then(|value| value.i()).map_err(|error| error.to_string())
    }).ok().and_then(|value| u32::try_from(value).ok())
        .filter(|value| [50, 75, 100, 125, 150, 200].contains(value)).unwrap_or(100)
}

pub fn playback_volume() -> u32 {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("playbackVolume"),
            jni::jni_sig!("(Landroid/app/Activity;)I"), &[JValue::Object(&activity)])
            .and_then(|value| value.i()).map_err(|error| error.to_string())
    }).ok().and_then(|value| u32::try_from(value).ok()).filter(|value| *value <= 100).unwrap_or(100)
}

pub fn last_audible_volume() -> u32 {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(&class, jni::jni_str!("lastAudibleVolume"),
            jni::jni_sig!("(Landroid/app/Activity;)I"), &[JValue::Object(&activity)])
            .and_then(|value| value.i()).map_err(|error| error.to_string())
    }).ok().and_then(|value| u32::try_from(value).ok())
        .filter(|value| (1..=100).contains(value)).unwrap_or(100)
}

/// Potentially blocking AudioTrack call; invoke on the background executor.
pub fn set_playback_volume(percent: u32) -> Result<(), String> {
    if percent > 100 { return Err("Unsupported playback volume".into()); }
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let ok = env.call_static_method(&class, jni::jni_str!("setPlaybackVolume"),
            jni::jni_sig!("(Landroid/app/Activity;I)Z"),
            &[JValue::Object(&activity), JValue::Int(percent as i32)])
            .and_then(|value| value.z()).map_err(|error| error.to_string())?;
        if ok { Ok(()) } else { Err("Audio output rejected the requested volume".into()) }
    })
}

/// Potentially blocking AudioTrack call; invoke on the background executor.
pub fn set_playback_speed(percent: u32) -> Result<(), String> {
    if ![50, 75, 100, 125, 150, 200].contains(&percent) { return Err("Unsupported playback speed".into()); }
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let ok = env.call_static_method(&class, jni::jni_str!("setPlaybackSpeed"),
            jni::jni_sig!("(Landroid/app/Activity;I)Z"),
            &[JValue::Object(&activity), JValue::Int(percent as i32)])
            .and_then(|value| value.z()).map_err(|error| error.to_string())?;
        if ok { Ok(()) } else { Err("Audio output rejected the requested speed".into()) }
    })
}

pub fn voice_preference() -> Voice {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let value = env
            .call_static_method(
                &class,
                jni::jni_str!("getVoicePreference"),
                jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"),
                &[JValue::Object(&activity)],
            )
            .and_then(|v| v.l())
            .map_err(|e| e.to_string())?;
        Ok(Voice::from_setting(&bridge::get_string(env, &value)))
    })
    .unwrap_or(Voice::Auto)
}
pub fn save_voice_preference(voice: Voice) -> Result<(), String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, CLASS)?;
        let value = env
            .new_string(voice.setting().as_ref())
            .map_err(|e| e.to_string())?;
        env.call_static_method(
            &class,
            jni::jni_str!("setVoicePreference"),
            jni::jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V"),
            &[JValue::Object(&activity), JValue::Object(&value)],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub type SaveOrder = Arc<(Mutex<()>, Mutex<HashMap<String, u64>>)>;
#[path = "progress_order.rs"]
mod progress_order;
#[path = "progress_checkpoint.rs"]
mod progress_checkpoint;
#[derive(Clone)]
pub struct ProgressSink {
    pub library: Arc<Library>,
    pub book: Arc<Book>,
    pub key: Option<String>,
    pub order: SaveOrder,
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    pub(crate) saved_speech: SavedSpeech,
}
fn save_segment(sink: &ProgressSink, segment: &Segment, sentence_finished: bool, alive: &AtomicBool) -> bool {
    let Some(id) = &sink.key else { return false };
    let Some(chapter) = sink.book.chapters.get(segment.chapter) else {
        return false;
    };
    let Some(sentence) = chapter.sentences.get(segment.sentence) else {
        return false;
    };
    if !alive.load(Ordering::Acquire) {
        return false;
    }
    // Reserve before waiting on disk I/O: a newer UI request must invalidate a
    // tracker save even if this worker is delayed behind an earlier write.
    let Some(revision) = progress_order::reserve_if_alive(&sink.order.1, id, alive) else {
        return false;
    };
    let Ok(_serial) = sink.order.0.lock() else {
        return false;
    };
    if !alive.load(Ordering::Acquire) || !progress_order::is_current(&sink.order.1, id, revision) {
        return false;
    }
    let progress = Progress { sentence_finished,
        completed_chapter_ms: None,
        chapter_id: chapter.id.clone(),
        sentence_index: segment.sentence,
        sentence_text: sentence.text.clone(),
        updated_at_ms: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
    };
    let preview = reader_library::ProgressPreview::for_position(&sink.book, segment.chapter, &progress);
    match sink.library.set_progress_with_preview(id, progress, preview) {
        Ok(()) => true,
        Err(error) => { log::error!("Saving background progress failed: {error}"); false }
    }
}
struct Paths {
    phonon: String,
    align: String,
    leokani: String,
    paradee: String,
    espeak: String,
    espeak_data: String,
    #[cfg(feature = "experimental-sky")]
    sky: String,
    #[cfg(feature = "reader-spooled-prefetch")]
    prefetch_cache: Option<(String, usize)>,
}

const KALE_ASSETS: &str = "kale-tts-1-nano";
const MESM_ASSETS: &str = "mesm-tts";
impl Paths {
    fn kale(&self) -> std::path::PathBuf {
        std::path::Path::new(&self.paradee).with_file_name("kale-tts-1-nano-b6ce188")
    }
    fn mesm(&self) -> std::path::PathBuf {
        std::path::Path::new(&self.paradee).with_file_name("mesm-tts-40a3b2a")
    }
}

/// These voices read with the bundled Paradee US English frontend. Files that
/// Chotu left behind are removed.
fn install_mesm(speaker: reader_tts::mesm::Speaker, paths: &Paths) -> Result<(), String> {
    install_paradee_if_needed(&paths.paradee)?;
    install_bundled_voice(&paths.mesm(), MESM_ASSETS, reader_tts::mesm::files(speaker))?;
    let _ = std::fs::remove_dir_all(std::path::Path::new(&paths.paradee).with_file_name("chotu-tts-v0.3-cb381ce"));
    Ok(())
}

fn install_british_dictionaries(paths: &Paths) -> Result<(), String> {
    install_bundled_voice(std::path::Path::new(&paths.paradee), "paradee-8m-v1.3",
        reader_tts::paradee::BRITISH_DICTIONARIES.map(std::path::PathBuf::from))
}

fn install_bundled_voice(root: &std::path::Path, bundle: &str, paths: impl IntoIterator<Item = std::path::PathBuf>)
    -> Result<(), String>
{
    use std::{fs, io, sync::Mutex};
    static COPY: Mutex<()> = Mutex::new(());
    let _guard = COPY.lock().map_err(|_| "Narration model install is unavailable")?;
    let missing: Vec<_> = paths.into_iter().filter(|path| !root.join(path).is_file()).collect();
    if missing.is_empty() { return Ok(()); }
    let apk = bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let value = env.call_method(&activity, jni::jni_str!("getPackageCodePath"),
            jni::jni_sig!("()Ljava/lang/String;"), &[])
            .and_then(|value| value.l()).map_err(|error| error.to_string())?;
        Ok(bridge::get_string(env, &value))
    })?;
    let copy = || -> Result<(), Box<dyn std::error::Error>> {
        let mut apk = zip::ZipArchive::new(fs::File::open(apk)?)?;
        for path in missing {
            let name = path.to_str().ok_or("Invalid bundled narration asset path")?;
            let mut asset = apk.by_name(&format!("assets/{bundle}/{name}"))?;
            let bytes = asset.size();
            if bytes == 0 || bytes > 32 * 1024 * 1024 { return Err("Unexpected narration asset size".into()); }
            let destination = root.join(&path);
            fs::create_dir_all(destination.parent().ok_or("Missing narration directory")?)?;
            let temporary = destination.with_extension("extracting");
            let result = (|| -> io::Result<()> {
                let mut file = fs::File::create(&temporary)?;
                if io::copy(&mut asset, &mut file)? != bytes {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Incomplete narration asset"));
                }
                file.sync_all()?;
                fs::rename(&temporary, &destination)
            })();
            if result.is_err() { let _ = fs::remove_file(&temporary); }
            result?;
        }
        Ok(())
    };
    copy().map_err(|error| format!("Could not install bundled {bundle} files: {error}"))
}

const PARADEE_FILES: [&str; 9] = ["paradee_int8.onnx", "config.json", "tokenizer.json",
    "g2p.onnx", "g2p.json.gz", "us_gold.json", "us_silver.json", "LICENSE", "LICENSE-misaki"];

fn paradee_installed(path: &str) -> bool {
    let path = std::path::Path::new(path);
    PARADEE_FILES.iter().all(|name| path.join(name).is_file())
}

fn paradee_bundled() -> Result<bool, String> {
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, "dev.gpui.mobile.ModelInstaller")?;
        env.call_static_method(&class, jni::jni_str!("hasBundledParadee"),
            jni::jni_sig!("(Landroid/app/Activity;)Z"), &[JValue::Object(&activity)])
            .and_then(|value| value.z()).map_err(|error| error.to_string())
    })
}

fn install_paradee_if_needed(path: &str) -> Result<(), String> {
    if paradee_installed(path) { return Ok(()); }
    bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, "dev.gpui.mobile.ModelInstaller")?;
        let value = env.call_static_method(&class, jni::jni_str!("installBundledParadee"),
            jni::jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"), &[JValue::Object(&activity)])
            .and_then(|value| value.l()).map_err(|error| error.to_string())?;
        if value.is_null() { Ok(()) } else { Err(bridge::get_string(env, &value)) }
    })
}
/// Prefer bundled mesm-tts Heart, then bundled Paradee, for playback and chapter
/// preparation, including the first run. Builds without a bundle still resolve
/// their installed models.
fn resolve_voice(voice: Voice, paths: &Paths) -> Result<Voice, String> {
    if let Some(speaker) = voice.paradee_speaker() {
        install_paradee_if_needed(&paths.paradee)?;
        if speaker.locale == "en-gb" { install_british_dictionaries(paths)?; }
        return Ok(voice);
    }
    if let Voice::Kale(speaker) = voice {
        install_bundled_voice(&paths.kale(), KALE_ASSETS, reader_tts::kale::files(speaker))?;
        return Ok(voice);
    }
    if let Voice::Mesm(speaker) = voice {
        install_mesm(speaker, paths)?;
        return Ok(voice);
    }
    Ok(if voice == Voice::Auto {
        // Auto defaults to mesm-tts Heart, bundled with its pronunciation data.
        match install_mesm(reader_tts::mesm::DEFAULT_SPEAKER, paths) {
            Ok(()) => return Ok(Voice::Mesm(reader_tts::mesm::DEFAULT_SPEAKER)),
            Err(error) => log::warn!("Bundled mesm-tts unavailable, trying other voices: {error}"),
        }
        if paradee_installed(&paths.paradee) || paradee_bundled()? {
            install_paradee_if_needed(&paths.paradee)?;
            return Ok(Voice::Paradee);
        }
        use reader_tts::selection::{InstalledModels, Model, Preference, select};
        let leokani = std::path::Path::new(&paths.leokani)
            .join("leokani-aligned.onnx")
            .is_file()
            && std::path::Path::new(&paths.leokani)
                .join("config.json")
                .is_file()
            && std::path::Path::new(&paths.espeak).is_file()
            && std::path::Path::new(&paths.espeak_data).is_dir();
        let phonon = probe_key::phonon_complete(std::path::Path::new(&paths.phonon));
        match select(
            Preference::Auto,
            InstalledModels { leokani, phonon },
            cached_probe(&paths.phonon, &paths.align, &library_path()?),
        ) {
            Some(choice) => match choice.model {
                Model::Leokani => Voice::Leokani,
                Model::Phonon => Voice::Phonon,
            },
            None => {
                #[cfg(feature = "experimental-sky")]
                if probe_key::sky_complete(std::path::Path::new(&paths.sky),
                    std::path::Path::new(&paths.espeak), std::path::Path::new(&paths.espeak_data)) {
                    return Ok(Voice::Sky);
                }
                return Err(crate::playback_status::NO_VOICE_INSTALLED.into());
            }
        }
    } else {
        voice
    })
}

fn voice_key(voice: Voice, paths: &Paths) -> Result<VoiceKey, String> {
    use std::path::{Path, PathBuf};
    let files: Vec<PathBuf> = match voice {
        Voice::Paradee | Voice::ParadeeSpeaker(_) => {
            let root = Path::new(&paths.paradee);
            let mut files: Vec<_> = PARADEE_FILES.iter().map(|name| root.join(name)).collect();
            if voice.paradee_speaker().is_some_and(|speaker| speaker.locale == "en-gb") {
                files.extend(reader_tts::paradee::BRITISH_DICTIONARIES.map(|name| root.join(name)));
            }
            files
        }
        Voice::Kale(speaker) => reader_tts::kale::files(speaker).into_iter().map(|name| paths.kale().join(name)).collect(),
        Voice::Mesm(speaker) => {
            let mut files: Vec<_> = reader_tts::mesm::files(speaker).into_iter().map(|name| paths.mesm().join(name)).collect();
            files.extend(PARADEE_FILES.iter().map(|name| Path::new(&paths.paradee).join(name)));
            files
        }
        Voice::Phonon => {
            let root = Path::new(&paths.phonon);
            [
                "config.json",
                "tokenizer.json",
                "model.q8.gguf",
                "default-voice.safetensors",
            ]
            .iter()
            .map(|name| root.join(name))
            .collect()
        }
        Voice::Leokani => {
            let root = Path::new(&paths.leokani);
            let g2p = root.join("g2p");
            let espeak_data = Path::new(&paths.espeak_data).join("espeak-ng-data");
            let mut paths = vec![
                root.join("leokani-aligned.onnx"),
                root.join("config.json"),
                PathBuf::from(&paths.espeak),
                espeak_data.clone(),
            ];
            paths.extend(
                ["en_dict", "phondata", "phonindex", "phontab", "voices"]
                    .iter()
                    .map(|name| espeak_data.join(name)),
            );
            paths.extend(crate::leokani_assets::CONTEXT_FILES.iter().map(|name| g2p.join(name)));
            paths
        }
        #[cfg(feature = "experimental-sky")]
        Voice::Sky => {
            let root = Path::new(&paths.sky);
            let data = Path::new(&paths.espeak_data).join("espeak-ng-data");
            let mut files = vec![root.join("config.json"), root.join("symbols.json"),
                root.join("onnx/duration.onnx"), root.join("onnx/decode.onnx"),
                PathBuf::from(&paths.espeak), data.clone()];
            files.extend(["en_dict", "phondata", "phonindex", "phontab", "voices"].iter().map(|name| data.join(name)));
            files
        }
        Voice::Auto => return Err("voice must be resolved before loading".into()),
    };
    let files = model_cache::ModelKey::inspect(files)
        .map_err(|e| format!("Cannot inspect voice files: {e}"))?;
    Ok(VoiceKey { voice, files })
}

fn load_voice_engine(voice: Voice, paths: &Paths, mut report: impl FnMut(Option<reader_tts::LoadStage>)) -> Result<VoiceEngine, String> {
    let result = (|| match voice {
        Voice::Paradee | Voice::ParadeeSpeaker(_) => {
            report(Some(reader_tts::LoadStage { label: "Loading Paradee", completed: 0, total: 1 }));
            reader_tts::Paradee::load_speaker(std::path::Path::new(&paths.paradee), voice.paradee_speaker().unwrap())
                .map(|engine| VoiceEngine::Waveform(WaveformEngine::Paradee(engine)))
                .map_err(|error| format!("Paradee 8M v1.3 unavailable: {error}"))
        }
        Voice::Mesm(speaker) => {
            report(Some(reader_tts::LoadStage { label: "Loading voice", completed: 0, total: 1 }));
            reader_tts::mesm::Mesm::load(&paths.mesm(), speaker, std::path::Path::new(&paths.paradee))
                .map(|engine| VoiceEngine::Waveform(WaveformEngine::Mesm(Box::new(engine))))
                .map_err(|error| format!("{} voice unavailable: {error}", speaker.name))
        }
        Voice::Kale(speaker) => {
            report(Some(reader_tts::LoadStage { label: "Loading Kale Nano", completed: 0, total: 1 }));
            reader_tts::kale::Kale::load(&paths.kale(), speaker)
                .map(|engine| VoiceEngine::Waveform(WaveformEngine::Kale(engine)))
                .map_err(|error| format!("Kale Nano unavailable: {error}"))
        }
        Voice::Phonon => {
            let path = &paths.phonon;
            if path.is_empty() || !std::path::Path::new(path).is_dir() {
                return Err(format!("Phonon model missing. Place the checkpoint in {path}"));
            }
            reader_tts::Phonon::load_reporting(path, |stage| report(Some(stage)))
                .map(VoiceEngine::Phonon).map_err(|e| e.to_string())
        }
        Voice::Leokani => {
            let dir = std::path::Path::new(&paths.leokani);
            report(Some(reader_tts::LoadStage { label: "Loading Leokani pronunciation", completed: 0, total: 3 }));
            let frontend = reader_tts::espeak::Espeak::load(
                &paths.espeak, Some(std::path::Path::new(&paths.espeak_data)),
            ).map_err(|e| format!("Leokani frontend unavailable ({}): {e}", paths.espeak_data))?;
            // Two threads improve cold sentence delivery on small CPU sets.
            // Keep the larger-pool limit and fall back to one on a single CPU.
            let available_cpus = std::thread::available_parallelism().map_or(1, |count| count.get());
            let threads = match available_cpus {
                1 => 1,
                2 | 3 => 2,
                _ => 3,
            };
            #[cfg(feature = "diagnostic-leokani-inference-threads")]
            let threads = if dir.join("diagnostic-one-thread").is_file() { 1 }
                else if dir.join("diagnostic-two-threads").is_file() { 2 }
                else if dir.join("diagnostic-three-threads").is_file() { 3 }
                else { threads };
            #[cfg(feature = "diagnostic-leokani-inference-threads")]
            log::info!("leokani_thread_study model_load threads={threads}");
            use reader_tts::leokani::Leokani;
            let model = dir.join("leokani-aligned.onnx");
            let config = dir.join("config.json");
            let mut report_model = |stage: reader_tts::LoadStage| {
                report(Some(reader_tts::LoadStage {
                    completed: stage.completed + 1, total: stage.total + 1, ..stage
                }));
            };
            #[cfg(not(feature = "benchmark"))]
            if let Some(graph) = crate::leokani_graph::integer_variant(&model) {
                // Keep each saved sentence's PCM and word intervals paired.
                // This execution variant uses the same installed voice identity.
                match Leokani::load_graph_reporting_with_threads(&graph, &config, threads, &mut report_model) {
                    Ok(tts) => {
                        log::info!("Leokani loaded the verified integer projection graph");
                        return Ok(VoiceEngine::Leokani(LeokaniEngine { tts, frontend, contextual: None }));
                    }
                    Err(error) => log::warn!("Leokani integer projection graph could not load, using installed graph: {error}"),
                }
            }
            let tts = Leokani::load_reporting_with_threads(&model, &config, threads, report_model)
                .map_err(|e| format!("Leokani model unavailable ({}): {e}", paths.leokani))?;
            Ok(VoiceEngine::Leokani(LeokaniEngine { tts, frontend, contextual: None }))
        }
        #[cfg(feature = "experimental-sky")]
        Voice::Sky => {
            report(Some(reader_tts::LoadStage { label: "Loading Sky pronunciation", completed: 0, total: 4 }));
            let frontend = reader_tts::espeak::Espeak::load(&paths.espeak, Some(std::path::Path::new(&paths.espeak_data)))
                .map_err(|e| format!("Sky frontend unavailable: {e}"))?;
            let tts = reader_tts::sky_v3::SkyV3::load_reporting(&paths.sky, 2,
                |stage| report(Some(reader_tts::LoadStage { completed: stage.completed + 1, total: stage.total + 1, ..stage })))
                .map_err(|e| format!("Sky model unavailable: {e}"))?;
            Ok(VoiceEngine::Sky(SkyEngine { tts, frontend }))
        }
        Voice::Auto => Err("voice must be resolved before loading".into()),
    })();
    report(None);
    result
}
struct Job {
    claimed: bool,
    start_chapter: usize,
    start_sentence: usize,
    alive: Arc<AtomicBool>,
    cancelled: flume::Receiver<()>,
    timeline: Timeline,
    voice: Voice,
    generation_speed_percent: u32,
    precise_word_timing: bool,
    paths: Paths,
    started: Sender<()>,
    result: Sender<Result<(), String>>,
    final_queue: async_channel::Sender<crate::queue_state::QueueState>,
    progress_sink: ProgressSink,
    sleep_epoch: u64,
    #[cfg(feature = "benchmark")]
    benchmark_run: Option<String>,
}
static NEXT_JOB: AtomicU64 = AtomicU64::new(1);
// Media-session Stop can arrive while a UI-initiated job is preparing but is
// not registered yet. Capture this at Play and fence registration against it.
static SERVICE_STOP_GENERATION: AtomicU64 = AtomicU64::new(0);
static JOBS: OnceLock<Mutex<HashMap<u64, Job>>> = OnceLock::new();
static ACTIVE: OnceLock<Mutex<HashMap<u64, active_queue::ActiveJob>>> = OnceLock::new();
type MediaRequest = (Arc<AtomicBool>, u64, crate::media_commands::Command);
static MEDIA_COMMAND_GENERATION: AtomicU64 = AtomicU64::new(0);
static MEDIA_JOB_HISTORY: OnceLock<Mutex<std::collections::VecDeque<(u64, std::sync::Weak<AtomicBool>)>>> = OnceLock::new();
fn media_job_history() -> &'static Mutex<std::collections::VecDeque<(u64, std::sync::Weak<AtomicBool>)>> {
    MEDIA_JOB_HISTORY.get_or_init(|| Mutex::new(std::collections::VecDeque::new()))
}
pub fn media_command_generation() -> u64 { MEDIA_COMMAND_GENERATION.load(Ordering::Acquire) }
#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_NarratorPlaybackService_nativeInvalidateNavigation(
    _env: jni::EnvUnowned<'_>, _class: jni::objects::JClass<'_>,
) { MEDIA_COMMAND_GENERATION.fetch_add(1, Ordering::AcqRel); }

static MEDIA_COMMANDS: OnceLock<(flume::Sender<MediaRequest>, flume::Receiver<MediaRequest>)> = OnceLock::new();
fn media_commands() -> &'static (flume::Sender<MediaRequest>, flume::Receiver<MediaRequest>) {
    MEDIA_COMMANDS.get_or_init(|| flume::bounded(16))
}
pub fn media_command_receiver() -> flume::Receiver<MediaRequest> { media_commands().1.clone() }
#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_NarratorPlaybackService_nativeNavigate(
    _env: jni::EnvUnowned<'_>, _class: jni::objects::JClass<'_>, job: i64, code: i32,
) {
    let Some(command) = crate::media_commands::Command::from_code(code) else { return; };
    let alive = media_job_history().lock().ok().and_then(|history| history.iter().rev()
        .find(|(id, _)| *id == job as u64).and_then(|(_, alive)| alive.upgrade()));
    if let Some(alive) = alive {
        let _ = media_commands().0.try_send((alive, media_command_generation(), command));
    }
}
fn jobs() -> &'static Mutex<HashMap<u64, Job>> {
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}
fn active() -> &'static Mutex<HashMap<u64, active_queue::ActiveJob>> {
    ACTIVE.get_or_init(|| Mutex::new(HashMap::new()))
}

struct PlaybackInference {
    job_id: u64,
    options: Arc<reader_tts::leokani::RunOptions>,
}

impl PlaybackInference {
    fn register(job_id: u64) -> Result<Option<Self>, String> {
        let options = Arc::new(reader_tts::leokani::RunOptions::new().map_err(|error| error.to_string())?);
        let registered = active().lock().ok().is_some_and(|mut registry| {
            registry.get_mut(&job_id).is_some_and(|job| {
                let options = options.clone();
                job.register_synthesis_cancel(move || {
                    #[cfg(feature = "diagnostic-preload-timing")]
                    log::info!("preload_contention terminate_playback_synthesis job={job_id}");
                    if let Err(error) = options.terminate() {
                        log::warn!("Could not terminate Leokani playback: {error}");
                    }
                })
            })
        });
        Ok(registered.then(|| Self { job_id, options }))
    }
}

impl Drop for PlaybackInference {
    fn drop(&mut self) {
        if let Ok(mut registry) = active().lock() {
            if let Some(job) = registry.get_mut(&self.job_id) { job.clear_synthesis_cancel(); }
        }
    }
}

// Keep untrusted EPUB metadata well below Android's Intent/Binder size limit.
fn media_label(value: &str) -> String { value.chars().take(512).collect() }

fn update_media_chapter(job: u64, title: &str) -> bool {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.NarratorPlaybackService")?;
        let title = env.new_string(media_label(title)).map_err(|error| error.to_string())?;
        env.call_static_method(&class, jni::jni_str!("updateChapter"),
            jni::jni_sig!("(JLjava/lang/String;)Z"),
            &[JValue::Long(job as i64), JValue::Object(&title)])
            .and_then(|value| value.z()).map_err(|error| error.to_string())
    }).unwrap_or(false)
}

fn schedule_media_artwork(job: u64, data_url: &str) {
    // Match the Java decoder's input bound before copying a cover through JNI.
    if data_url.len() > 8 * 1024 * 1024 { return; }
    let _ = bridge::with_env(|env| {
        let class = bridge::find_app_class(env, "dev.gpui.mobile.NarratorPlaybackService")?;
        let cover = env.new_string(data_url).map_err(|error| error.to_string())?;
        env.call_static_method(&class, jni::jni_str!("scheduleArtwork"),
            jni::jni_sig!("(JLjava/lang/String;)V"),
            &[JValue::Long(job as i64), JValue::Object(&cover)]).map_err(|error| error.to_string())?;
        Ok(())
    });
}

pub fn service_stop_generation() -> u64 {
    SERVICE_STOP_GENERATION.load(Ordering::Acquire)
}

fn signal_cancelled_jobs() {
    let mut active = active().lock().unwrap_or_else(|error| error.into_inner());
    active_queue::signal_cancelled(&mut active);
}

/// Schedule synthesis on a Java service-owned worker; UI only waits for result.
pub fn play(
    start_chapter: usize,
    start_sentence: usize,
    start_paused: bool,
    alive: Arc<AtomicBool>,
    active_job: Arc<AtomicU64>,
    timeline: Timeline,
    voice: Voice,
    generation_speed_percent: u32,
    precise_word_timing: bool,
    progress_sink: ProgressSink,
    sleep_epoch: u64,
    service_stop_generation: u64,
    final_queue: async_channel::Sender<crate::queue_state::QueueState>,
    #[cfg(feature = "benchmark")]
    benchmark_run: Option<String>,
) -> Result<PlaybackEnd, String> {
    if !alive.load(Ordering::Acquire) {
        return Ok(PlaybackEnd::Cancelled);
    }
    #[cfg(feature = "diagnostic-startup-delay")]
    {
        log::info!("startup_delay before_registration");
        std::thread::sleep(std::time::Duration::from_secs(3));
        if !alive.load(Ordering::Acquire) { return Ok(PlaybackEnd::Cancelled); }
    }
    let gate = PROBE_GATE.lock().map_err(|_| "probe state unavailable")?;
    if !alive.load(Ordering::Acquire) {
        return Ok(PlaybackEnd::Cancelled);
    }
    PROBE_CANCEL.store(true, Ordering::Release);
    init_audio_class()?;
    let paths = Paths {
        phonon: model_path()?,
        align: align_model_path()?,
        leokani: path_method(2)?,
        paradee: path_method(8)?,
        espeak: path_method(3)?,
        espeak_data: path_method(4)?,
        #[cfg(feature = "experimental-sky")]
        sky: path_method(7)?,
        #[cfg(feature = "reader-spooled-prefetch")]
        prefetch_cache: prefetch_cache(),
    };
    let voice = resolve_voice(voice, &paths)?;
    let precise_word_timing = precise_word_timing
        && (voice == Voice::Leokani || !voice.model_word_timing());
    if voice == Voice::Phonon && !precise_word_timing && cfg!(any(
        feature = "benchmark-cold-align-overlap", feature = "benchmark-lazy-align",
        feature = "benchmark-phonon-deferred-windowed", feature = "benchmark-phonon-pipeline",
        feature = "benchmark-phonon-long-stream")) {
        return Err("This experimental Phonon mode requires precise word timing.".into());
    }
    if !alive.load(Ordering::Acquire) {
        return Ok(PlaybackEnd::Cancelled);
    }
    // The cache can be inspected while the service is still starting or a
    // previous producer owns the engine. Precise external alignment still
    // needs its worker to confirm the alignment key.
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    {
        let disk = PreparedDisk::for_book(progress_sink.library.clone(), progress_sink.key.clone(), progress_sink.saved_speech.clone());
        if let Ok(mut state) = timeline.lock() { state.cache_disk = disk; }
    }
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    if !voice.forced_alignment() || !precise_word_timing {
        if let Ok(key) = voice_key(voice, &paths) {
            if let Ok(mut state) = timeline.lock() {
                state.cache_voice = Some(Arc::new(key));
                state.cache_generation_speed = generation_speed_percent;
                state.cache_alignment = voice.forced_alignment().then_some(None);
                state.cache_identity_ready = true;
            }
        }
    }
    let id = NEXT_JOB.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut state) = timeline.lock() { state.output_submission.bind(id); }
    // This allocation belongs to one UI playback session; a cancelled worker
    // cannot publish its job into the replacement session's handle.
    active_job.store(id, Ordering::Release);
    let media_chapter = media_label(&progress_sink.book.place_name(start_chapter, 0));
    let media_book = media_label(&progress_sink.book.title);
    let media_author = media_label(&progress_sink.book.author);
    let (started_tx, started_rx) = channel();
    let (result_tx, result_rx) = channel();
    let (cancel_signal, cancelled) = flume::bounded::<()>(0);
    jobs().lock().map_err(|_| "job queue poisoned")?.insert(
        id,
        Job {
            claimed: false,
            start_chapter,
            start_sentence,
            alive: alive.clone(),
            cancelled,
            timeline,
            voice,
            generation_speed_percent,
            precise_word_timing,
            paths,
            started: started_tx,
            result: result_tx,
            final_queue,
            progress_sink,
            sleep_epoch,
            #[cfg(feature = "benchmark")]
            benchmark_run,
        },
    );
    let registered = {
        let mut active = active().lock().map_err(|_| "job state poisoned")?;
        active_queue::register_if_current(
            &mut active, &SERVICE_STOP_GENERATION, service_stop_generation,
            id, alive.clone(), cancel_signal,
        )
    };
    drop(gate);
    if !registered {
        jobs().lock().ok().map(|mut jobs| jobs.remove(&id));
        return Ok(PlaybackEnd::Cancelled);
    }
    if !alive.load(Ordering::Acquire) {
        jobs().lock().ok().map(|mut jobs| jobs.remove(&id));
        active().lock().ok().map(|mut jobs| jobs.remove(&id));
        return Ok(PlaybackEnd::Cancelled);
    }
    if let Ok(mut history) = media_job_history().lock() {
        if history.len() == 32 { history.pop_front(); }
        history.push_back((id, Arc::downgrade(&alive)));
    }
    #[cfg(feature = "reader-active-sleep")]
    if let Ok(mut state) = sleep_state().lock() {
        if alive.load(Ordering::Acquire) && state.timer.is_current(sleep_epoch) {
            let epoch = state.active_epoch;
            state.active.bind_job(epoch, id);
        }
    }
    let launch = bridge::with_env(|env| {
        let activity = bridge::activity(env)?;
        let class = bridge::find_app_class(env, "dev.gpui.mobile.NarratorPlaybackService")?;
        let chapter = env.new_string(&media_chapter).map_err(|error| error.to_string())?;
        let book = env.new_string(&media_book).map_err(|error| error.to_string())?;
        let author = env.new_string(&media_author).map_err(|error| error.to_string())?;
        env.call_static_method(
            &class,
            jni::jni_str!("begin"),
            jni::jni_sig!("(Landroid/app/Activity;JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)Z"),
            &[JValue::Object(&activity), JValue::Long(id as i64), JValue::Object(&chapter),
                JValue::Object(&book), JValue::Object(&author), JValue::Bool(start_paused)],
        )
        .and_then(|v| v.z())
        .map_err(|e| e.to_string())
    });
    if !matches!(launch, Ok(true)) {
        jobs().lock().ok().map(|mut jobs| jobs.remove(&id));
        active().lock().ok().map(|mut jobs| jobs.remove(&id));
        if !alive.load(Ordering::Acquire) {
            return Ok(PlaybackEnd::Cancelled);
        }
        return Err("Unable to start Android playback service".into());
    }
    match job_wait::receive(
        &started_rx,
        &alive,
        Some(std::time::Duration::from_secs(15)),
    ) {
        job_wait::Outcome::Value(()) => {}
        outcome => {
            alive.store(false, Ordering::Release);
            jobs().lock().ok().map(|mut jobs| jobs.remove(&id));
            active().lock().ok().map(|mut jobs| jobs.remove(&id));
            return if outcome == job_wait::Outcome::Cancelled {
                Ok(PlaybackEnd::Cancelled)
            } else {
                Err("Android playback service did not start".into())
            };
        }
    }
    job_wait::playback_result(job_wait::receive(&result_rx, &alive, None))
}

#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_GpuiInputActivity_nativePreloadForeground(
    _env: jni::EnvUnowned<'_>,
    _class: jni::objects::JClass<'_>,
    visible: jni::sys::jboolean,
) {
    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    chapter_preload_worker::set_foreground(visible);
    #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
    let _ = visible;
}

/// A private copy of a book another app shared, or why it could not be read.
type SharedBook = Result<std::path::PathBuf, String>;
fn shared_books() -> &'static (flume::Sender<SharedBook>, flume::Receiver<SharedBook>) {
    static BOOKS: OnceLock<(flume::Sender<SharedBook>, flume::Receiver<SharedBook>)> = OnceLock::new();
    BOOKS.get_or_init(flume::unbounded)
}
/// Books wait here until the reader exists, so a share can start the app.
pub fn shared_book_receiver() -> flume::Receiver<SharedBook> { shared_books().1.clone() }

#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_OpenBookActivity_nativeOpenBook<'local>(
    mut env: jni::EnvUnowned<'local>,
    _class: jni::objects::JClass<'local>,
    path: jni::objects::JString<'local>,
    error: jni::objects::JString<'local>,
) {
    let _ = env.with_env(|env| -> jni::errors::Result<()> {
        let book = if path.is_null() { Err(error.try_to_string(env)?) } else { Ok(std::path::PathBuf::from(path.try_to_string(env)?)) };
        let _ = shared_books().0.send(book);
        Ok(())
    });
}

#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_NarratorAudio_nativeTrimCaches(
    _env: jni::EnvUnowned<'_>,
    _class: jni::objects::JClass<'_>,
) {
    #[cfg(feature = "diagnostic-preload-timing")]
    log::info!("preload_test_memory_trim");
    invalidate_sentence_cache();
    model_cache::trim_when_idle(&PLAYBACK, &ALIGNER);
}

#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_NarratorPlaybackService_nativeClaim(
    _env: jni::EnvUnowned<'_>,
    _class: jni::objects::JClass<'_>,
    id: i64,
) -> jni::sys::jboolean {
    let pending = jobs()
        .lock()
        .ok()
        .and_then(|mut jobs| {
            let job = jobs.get_mut(&(id as u64))?;
            Some(job_claim::claim(&mut job.claimed, &job.alive))
        })
        .unwrap_or(false);
    pending
}

#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_NarratorPlaybackService_nativeRun(
    _env: jni::EnvUnowned<'_>,
    _class: jni::objects::JClass<'_>,
    id: i64,
) {
    let id = id as u64;
    let job = jobs().lock().ok().and_then(|mut jobs| jobs.remove(&id));
    if let Some(job) = job {
        let _ = job.started.send(());
        #[cfg(feature = "reader-active-sleep")]
        let monitor = {
            let running = Arc::new(AtomicBool::new(true));
            let monitor_running = running.clone();
            let monitor_alive = job.alive.clone();
            let epoch = job.sleep_epoch;
            let thread = std::thread::Builder::new().name("narrator-sleep-clock".into()).spawn(move || {
                while monitor_running.load(Ordering::Acquire) && monitor_alive.load(Ordering::Acquire) {
                    poll_active_sleep(id, epoch, &monitor_alive);
                    std::thread::park_timeout(std::time::Duration::from_millis(100));
                }
            });
            if let Err(error) = &thread { log::error!("Could not start sleep clock monitor: {error}"); }
            (running, thread.ok())
        };
        let final_timeline = job.timeline.clone();
        let result = play_inner(
            id,
            job.start_chapter,
            job.start_sentence,
            job.alive,
            job.cancelled,
            job.timeline,
            job.voice,
            job.generation_speed_percent,
            job.precise_word_timing,
            job.paths,
            job.progress_sink,
            job.sleep_epoch,
            #[cfg(feature = "benchmark")]
            job.benchmark_run,
        );
        #[cfg(feature = "reader-active-sleep")]
        {
            monitor.0.store(false, Ordering::Release);
            if let Some(thread) = monitor.1 {
                thread.thread().unpark();
                if thread.join().is_err() { log::error!("Sleep clock monitor exited unexpectedly"); }
            }
        }
        // play_inner returns after its scoped producer and output workers
        // have exited. A cancelled UI caller may already have moved on.
        if let Ok(state) = final_timeline.lock() {
            let _ = job.final_queue.try_send(state.queue.clone());
        }
        let _ = job.result.send(result);
    }
    if let Ok(mut jobs) = active().lock() {
        jobs.remove(&id);
    }
}
#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_NarratorPlaybackService_nativeCancel(
    _env: jni::EnvUnowned<'_>,
    _class: jni::objects::JClass<'_>,
) {
    let mut jobs = active().lock().unwrap_or_else(|error| error.into_inner());
    active_queue::cancel_all(&mut jobs, &SERVICE_STOP_GENERATION);
}

#[no_mangle]
pub extern "C" fn Java_dev_gpui_mobile_NarratorPlaybackService_nativeCancelJob(
    _env: jni::EnvUnowned<'_>,
    _class: jni::objects::JClass<'_>,
    id: jni::sys::jlong,
) {
    let mut jobs = active().lock().unwrap_or_else(|error| error.into_inner());
    active_queue::cancel_job(&mut jobs, id as u64);
}

fn play_inner(
    job_id: u64,
    start_chapter: usize,
    start_sentence: usize,
    alive: Arc<AtomicBool>,
    cancelled: flume::Receiver<()>,
    timeline: Timeline,
    voice: Voice,
    generation_speed_percent: u32,
    precise_word_timing: bool,
    paths: Paths,
    progress_sink: ProgressSink,
    sleep_epoch: u64,
    #[cfg(feature = "benchmark")]
    benchmark_run: Option<String>,
) -> Result<(), String> {
    let generation_speed = generation_speed_percent as f32 / 100.;
    // The cursor describes real future work even while the voice model is
    // loading. It is a plan, not a claim that PCM has been generated.
    #[cfg(not(feature = "benchmark-leokani-primed"))]
    if let Some(first) = reader_epub::speech_cursor::SpeechCursor::new(
        &progress_sink.book, start_chapter, start_sentence).next() {
        if let Ok(mut state) = timeline.lock() {
            state.queue.plan_from((first.chapter, first.sentence),
                progress_sink.book.chapters[first.chapter].sentences.len());
        }
    }
    #[cfg(feature = "benchmark")]
    let benchmark_run = benchmark_run.as_deref();
    #[cfg(feature = "benchmark")]
    macro_rules! emit_playback_event {
        ($name:expr, $values:expr $(,)?) => {
            if let Some(id) = benchmark_run {
                crate::benchmark::emit_for(id, $name, $values);
            }
        };
    }
    #[cfg(feature = "benchmark")]
    emit_playback_event!("model_load_start", serde_json::json!({}));
    #[cfg(all(not(narrator_fast_cached_start), any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing")))]
    let lock_started = std::time::Instant::now();
    let Some(_session_guard) = cancellable_lock::acquire(&PLAYBACK_SESSION, &alive, |duration| {
        matches!(cancelled.recv_timeout(duration), Err(flume::RecvTimeoutError::Timeout))
    }).map_err(|_| "audio session lock poisoned")? else { return Ok(()); };
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
    log::info!("preload_contention playback_lock_wait job={job_id}");
    #[cfg(not(narrator_fast_cached_start))]
    let Some(mut guard) = cancellable_lock::acquire(&PLAYBACK, &alive, |duration| {
        matches!(cancelled.recv_timeout(duration), Err(flume::RecvTimeoutError::Timeout))
    }).map_err(|_| "audio engine lock poisoned")? else {
        #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
        log::info!("preload_contention playback_lock_cancelled job={job_id} wait_ms={}", lock_started.elapsed().as_millis());
        return Ok(());
    };
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
    log::info!("preload_contention playback_lock job={job_id} wait_ms={}", lock_started.elapsed().as_millis());
    // The session guard prevents a replacement AudioTrack from starting
    // before this cancelled worker restores interruption and exits.
    if !prepare_guard::prepare_if_alive(&alive, || bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(class, jni::jni_str!("prepareSession"), jni::jni_sig!("(J)V"),
            &[JValue::Long(job_id as i64)])
            .map_err(|e| e.to_string())?;
        Ok(())
    }), interrupt_output)? {
        return Ok(());
    }
    // Lock in the same order for every playback. Release the acoustic model
    // before loading the low-end voice, and keep at most one voice engine.
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(not(feature = "benchmark-cold-align-overlap"))]
    let mut align_guard = if voice == Voice::Leokani || cfg!(feature = "benchmark-phonon-deferred-windowed") || !cfg!(feature = "benchmark-lazy-align") {
        ALIGNER.lock().ok()
    } else { None };
    // In the opt-in benchmark candidate the alignment worker owns its lock;
    // low-end sessions retain the original clear-before-voice behavior.
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(feature = "benchmark-cold-align-overlap")]
    let mut align_guard = if voice == Voice::Leokani { ALIGNER.lock().ok() } else { None };
    #[cfg(not(narrator_fast_cached_start))]
    if voice == Voice::Leokani || !precise_word_timing || cfg!(feature = "benchmark-phonon-deferred-windowed") {
        if let Some(cache) = align_guard.as_mut() {
            cache.clear();
        }
    }
    #[cfg(not(narrator_fast_cached_start))]
    let key = voice_key(voice, &paths)?;
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    let cache_voice_key = Arc::new(key.clone());
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    if let Ok(mut shared) = timeline.lock() {
        shared.cache_voice = Some(cache_voice_key.clone());
        shared.cache_generation_speed = generation_speed_percent;
    }
    if !alive.load(Ordering::Acquire) {
        return Ok(());
    }
    #[cfg(not(narrator_fast_cached_start))]
    let voice_engine = guard.get_or_try_load(key, || load_voice_engine(voice, &paths, |stage| {
        if let Ok(mut shared) = timeline.lock() { shared.voice_loading = stage; }
    }))?;
    if !alive.load(Ordering::Acquire) {
        return Ok(());
    }
    #[cfg(not(narrator_fast_cached_start))]
    let rate = model_rate::validate(voice_engine.sample_rate())?;
    #[cfg(narrator_fast_cached_start)]
    let rate = 24_000;
    // An unsupported or missing aligner should not make the voice unusable.
    // Surface the loss of word highlighting; never invent timing boundaries.
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    let mut phonon_alignment_cache_key = None;
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(all(not(feature = "benchmark-cold-align-overlap"), not(feature = "benchmark-lazy-align"), not(feature = "benchmark-phonon-deferred-windowed")))]
    let mut aligner = if voice.forced_alignment() && precise_word_timing {
        let dir = std::path::Path::new(&paths.align);
        let files = [dir.join("model_int8.onnx"), dir.join("vocab.json")];
        let result = match align_guard.as_mut() {
            Some(cache) => model_cache::ModelKey::inspect(&files)
                .map_err(|e| e.to_string())
                .and_then(|key| {
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let cached_key = key.clone();
                    let aligner = cache.get_or_try_load(key, || {
                        if !files.iter().all(|path| path.is_file()) {
                            return Err("alignment model is missing".into());
                        }
                        reader_align::Wav2VecAligner::load(&files[0], &files[1])
                            .map_err(|e| e.to_string())
                    })?;
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    { phonon_alignment_cache_key = Some(cached_key); }
                    Ok(aligner)
                }),
            None => Err("alignment engine unavailable".into()),
        };
        match result {
            Ok(aligner) => Some(aligner),
            Err(reason) => {
                log::warn!("Word alignment unavailable: {reason}");
                if let Ok(mut shared) = timeline.lock() {
                    shared.warning = Some(crate::playback_status::WORD_TIMING_UNAVAILABLE.into());
                }
                None
            }
        }
    } else {
        if voice == Voice::Phonon && !precise_word_timing {
            if let Ok(mut shared) = timeline.lock() {
                shared.warning = Some("Phonon word highlighting is off in settings.".into());
            }
        }
        None
    };
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    let alignment_files_missing = !alignment_files_present(&paths.align);
    #[cfg(not(narrator_fast_cached_start))]
    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    if let Ok(mut shared) = timeline.lock() {
        // A missing model can reuse known unaligned audio; an installed but
        // failed aligner remains unknown and cannot reuse such entries.
        shared.cache_alignment = if !voice.forced_alignment() { None } else {
            crate::sentence_cache::active_alignment_key(precise_word_timing, alignment_files_missing,
                phonon_alignment_cache_key.as_ref()).map(|key| key.cloned().map(Arc::new))
        };
        shared.cache_identity_ready = true;
    }
    if !alive.load(Ordering::Acquire) {
        return Ok(());
    }
    #[cfg(not(narrator_fast_cached_start))]
    let (engine, mut leokani, mut sky, mut waveform): (_, _, Option<&mut SkyEngine>, _) = match voice_engine {
        VoiceEngine::Phonon(engine) => (Some(&*engine), None, None, None),
        VoiceEngine::Leokani(engine) => {
            // Retry an optional frontend that was unavailable during a prior
            // load; a transient failure must not disable it for the lifetime
            // of an otherwise healthy cached speech model.
            if engine.contextual.is_none() {
                engine.contextual = reader_tts::g2p_context::ContextG2p::load(
                    std::path::Path::new(&paths.leokani).join("g2p"),
                )
                .ok();
            }
            (None, Some(engine), None, None)
        }
        #[cfg(feature = "experimental-sky")]
        VoiceEngine::Sky(engine) => (None, None, Some(engine), None),
        VoiceEngine::Waveform(engine) => (None, None, None, Some(engine)),
    };
    if !alive.load(Ordering::Acquire) {
        return Ok(());
    }
    // Benchmark events name the voice that actually generated the PCM; the
    // waveform path below is shared by Phonon, Paradee, Kale and mesm-tts.
    #[allow(unused_variables)]
    let bench_model: &'static str = match voice {
        Voice::Leokani => "leokani", Voice::Phonon => "phonon",
        Voice::Paradee | Voice::ParadeeSpeaker(_) => "paradee",
        Voice::Kale(_) => "kale",
        Voice::Mesm(_) => "mesm",
        #[cfg(feature = "experimental-sky")]
        Voice::Sky => "sky", Voice::Auto => "auto",
    };
    #[cfg(feature = "benchmark")]
    emit_playback_event!(
        "model_ready",
        serde_json::json!({"model": bench_model,
            "alignment_pending": (cfg!(feature = "benchmark-cold-align-overlap") || cfg!(feature = "benchmark-lazy-align") || cfg!(feature = "benchmark-phonon-deferred-windowed")) && voice == Voice::Phonon,
            "alignment_deferred": (cfg!(feature = "benchmark-lazy-align") || cfg!(feature = "benchmark-phonon-deferred-windowed")) && voice == Voice::Phonon,
            "sentence_stage": cfg!(feature = "benchmark-sentence-stage"),
            "generation_speed_percent": generation_speed_percent,
            "prefetch_stage": cfg!(feature = "reader-prefetch-stage"),
            "spooled_prefetch": cfg!(feature = "reader-spooled-prefetch"),
            "sentence_cache": cfg!(feature = "benchmark-sentence-cache"),
            "phonon_pipeline": cfg!(feature = "benchmark-phonon-pipeline"),
            "phonon_first_write_gate": cfg!(feature = "benchmark-pipeline-first-write")}),
    );
    // Bounded lookahead lets inference and alignment for the next sentence run
    // concurrently while the current sentence is being consumed by AudioTrack.
    std::thread::scope(|scope| -> Result<(), String> {
        #[cfg(all(feature = "benchmark-sentence-trace", not(feature = "benchmark-cold-align-overlap")))]
        let trace_run_id = benchmark_run.map(str::to_owned);
        type SentenceMetadata = (Vec<TimedWord>, usize, usize, Option<&'static str>);
        #[cfg(feature = "benchmark-phonon-deferred-windowed")]
        type QueueMetadata = (SentenceMetadata, Option<Arc<deferred_align_gate::Slot>>);
        #[cfg(not(feature = "benchmark-phonon-deferred-windowed"))]
        type QueueMetadata = SentenceMetadata;
        #[cfg(narrator_fast_cached_start)]
        let producer_cancelled = cancelled.clone();
        let (tx, rx) = pcm_queue::channel::<QueueMetadata>(
            pcm_queue::QUEUE_SLOTS, cancelled,
        );
        let tracking = Arc::new(AtomicBool::new(true));
        let tracker_running = tracking.clone();
        let tracker_alive = alive.clone();
        let tracker_timeline = timeline.clone();
        let tracker_sink = progress_sink.clone();
        #[cfg(feature = "benchmark-active-clock")]
        let active_clock_trace = benchmark_run.map(str::to_owned);
        let tracker = scope.spawn(move || {
            #[cfg(feature = "benchmark-active-clock")]
            let mut active_clock_last = std::time::Instant::now() - std::time::Duration::from_secs(1);
            #[cfg(feature = "benchmark-active-clock")]
            let mut active_clock_count = 0usize;
            if let Some(cover) = tracker_sink.book.cover.as_deref() {
                schedule_media_artwork(job_id, cover);
            }
            let mut save_schedule = progress_checkpoint::SaveSchedule::new(std::time::Instant::now());
            #[cfg(feature = "experimental-chapter-sleep-gate")]
            let mut last_saved_finished = None;
            let mut current: Option<Segment> = None;
            let mut metadata_chapter = start_chapter;
            let mut pruner = timeline_prune::Pruner::default();
            while tracker_running.load(Ordering::Acquire) && tracker_alive.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if !tracker_running.load(Ordering::Acquire)
                    || !tracker_alive.load(Ordering::Acquire)
                {
                    break;
                }
                #[cfg(feature = "reader-active-sleep")]
                let (pending_expiry, observed_revision) = sleep_state().lock().ok()
                    .map(|state| (state.active.pending_expiry(), Some(state.active.revision)))
                    .unwrap_or_default();
                let Some((frame, paused)) = position_sample::tracker_sample(position_frames_for_job(job_id), paused()) else {
                    // A failed JNI read is not an observation. Keep the last
                    // segment, pause state, and timer progress until both
                    // values can be sampled again.
                    continue;
                };
                #[cfg(feature = "benchmark-active-clock")]
                if active_clock_count < 120 && active_clock_last.elapsed() >= std::time::Duration::from_millis(250) {
                    if let (Some(id), Some(active_ms)) = (active_clock_trace.as_deref(), active_millis_for_job(job_id)) {
                        crate::benchmark::emit_repeated_for(id, "active_clock_sample", serde_json::json!({
                            "job": job_id, "active_ms": active_ms, "frame": frame, "paused": paused,
                        }));
                        active_clock_count += 1;
                        active_clock_last = std::time::Instant::now();
                    }
                }
                #[cfg(feature = "experimental-chapter-sleep-gate")]
                let mut confirmed_current_completion = false;
                #[cfg(feature = "experimental-chapter-sleep-gate")]
                let mut checkpoint_observed = false;
                if let Ok(mut shared) = tracker_timeline.lock() {
                    if let Some((key, end)) = shared.segments.last().map(|s| ((s.chapter, s.sentence), s.end)) {
                        let eligible = shared.queue.completion_eligible(key);
                        let submitted = shared.submitted_frames;
                        shared.completion.observe_submitted(frame, key, end, submitted, eligible);
                    } else {
                        shared.completion.observe(frame);
                    }
                    progress_checkpoint::observe(
                        &shared.segments, frame, &mut current,
                        |segment| segment.start,
                    );
                    #[cfg(feature = "experimental-chapter-sleep-gate")]
                    {
                        confirmed_current_completion = current.as_ref().is_some_and(|segment|
                            shared.completion.snapshot().contains(&(segment.chapter, segment.sentence)));
                        checkpoint_observed = true;
                    }
                    let (words, segments) = pruner.prefixes(
                        frame,
                        paused,
                        24_000 * 2,
                        shared.words.iter().map(|word| word.end),
                        shared.segments.iter().map(|segment| segment.end),
                    );
                    shared.words.drain(..words);
                    shared.segments.drain(..segments);
                }
                if let Some(chapter) = current.as_ref().map(|segment| segment.chapter)
                    .filter(|chapter| *chapter != metadata_chapter) {
                    if let Some(info) = tracker_sink.book.chapters.get(chapter) {
                        if update_media_chapter(job_id, &info.title) { metadata_chapter = chapter; }
                    }
                }
                {
                    #[cfg(feature = "reader-active-sleep")]
                    let active_sample = active_sleep_sample_needed(job_id, sleep_epoch)
                        .then(|| active_millis_for_job(job_id)).flatten();
                    let expired = sleep_state()
                        .lock()
                        .map(|mut state| {
                            if !tracker_alive.load(Ordering::Acquire)
                                || !state.timer.is_current(sleep_epoch)
                            {
                                return None;
                            }
                            state.timer.observe(sleep_epoch, frame);
                            #[cfg(feature = "reader-active-sleep")]
                            {
                                // A previously requested timer pause has now
                                // reached the output. Do this before polling:
                                // a pause sample taken before a new expiry must
                                // not acknowledge that new expiry.
                                if paused { if let Some(ticket) = pending_expiry.filter(|(_, job, _)| *job == job_id) {
                                    state.active.acknowledge_pause(ticket);
                                } }
                                let observed_chapter = observed_revision.zip(current.as_ref().map(|segment| segment.chapter));
                                state.poll_active(sleep_epoch, job_id, active_sample, observed_chapter, true)
                            }
                            #[cfg(not(feature = "reader-active-sleep"))]
                            {
                                if frame != 0 && current.as_ref().is_some_and(|segment| {
                                    state.timer.tick(sleep_epoch, frame, segment.chapter)
                                }) { state.preset = SleepPreset::Off; Some(state.revision) } else { None }
                            }
                        })
                        .unwrap_or(None);
                    #[cfg(feature = "reader-active-sleep")]
                    { let _ = expired; retry_active_sleep_pause(job_id, sleep_epoch, &tracker_alive); }
                    #[cfg(not(feature = "reader-active-sleep"))]
                    if expired.is_some_and(|revision| !request_pause_for_job(job_id, revision)) {
                        log::warn!("Sleep timer could not pause the playback service");
                    }
                }
                #[cfg(feature = "experimental-chapter-sleep-gate")]
                let completion_due = progress_checkpoint::paused_completion_needs_save(paused,
                    current.as_ref().map(|segment| (segment.chapter, segment.sentence)),
                    confirmed_current_completion, last_saved_finished);
                #[cfg(not(feature = "experimental-chapter-sleep-gate"))]
                let completion_due = false;
                #[cfg(not(feature = "experimental-chapter-sleep-gate"))]
                let checkpoint_observed = true;
                let now = std::time::Instant::now();
                let save_due = save_schedule.due(now, paused, completion_due);
                if frame != 0 && checkpoint_observed && save_due {
                    if let Some(segment) = &current {
                        #[cfg(feature = "experimental-chapter-sleep-gate")]
                        let finished = confirmed_current_completion;
                        #[cfg(not(feature = "experimental-chapter-sleep-gate"))]
                        let finished = false;
                        let saved = save_segment(&tracker_sink, segment, finished, &tracker_alive);
                        save_schedule.attempted(std::time::Instant::now(), saved);
                        #[cfg(feature = "experimental-chapter-sleep-gate")]
                        if saved { last_saved_finished = finished.then_some((segment.chapter, segment.sentence)); }
                    }
                }
            }
            current
        });
        let producer_alive = alive.clone();
        // Stop generating after a consumer/output failure without changing
        // `alive`, which is reserved for external session cancellation.
        let producer_running = Arc::new(AtomicBool::new(true));
        let producer_allowed = producer_running.clone();
        #[cfg(feature = "benchmark-pipeline-first-write")]
        let (first_write_tx, first_write_rx) = sync_channel::<()>(1);
        #[cfg(feature = "benchmark-pipeline-first-write")]
        let pipeline_worker_done = Arc::new(AtomicBool::new(false));
        let producer_book = progress_sink.book.clone();
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        let cache_disk = timeline.lock().ok().and_then(|state| state.cache_disk.clone());
        #[cfg(feature = "benchmark-phonon-deferred-windowed")]
        #[cfg(not(feature = "benchmark-phonon-lookahead-align"))]
        let deferred_gate = Arc::new(deferred_align_gate::Gate::default());
        #[cfg(feature = "benchmark-phonon-lookahead-align")]
        let deferred_gate = Arc::new(deferred_align_gate::Gate::with_capacity(2));
        #[cfg(feature = "benchmark-phonon-deferred-windowed")]
        let deferred_output = deferred_align_gate::OutputLifetime::default();
        #[cfg(feature = "benchmark-phonon-startup-align")]
        let startup_gate = Arc::new(startup_align::Gate::<deferred_align_gate::Slot>::default());
        #[cfg(feature = "benchmark-phonon-deferred-windowed")]
        let deferred_requests = {
            type Job = (Arc<deferred_align_gate::Slot>, Vec<f32>, Vec<reader_align::SpokenWord>, usize, usize, usize, String);
            let (sender, receiver) = sync_channel::<Job>(1);
            let worker_gate = deferred_gate.clone();
            let worker_timeline = timeline.clone();
            let worker_alive = alive.clone();
            let worker_allowed = deferred_output.allowed();
            #[cfg(feature = "benchmark-phonon-startup-align")]
            let worker_startup = startup_gate.clone();
            let worker_run = benchmark_run.map(str::to_owned);
            let worker_align_path = paths.align.clone();
            let worker_permit = if voice == Voice::Phonon { deferred_align_gate::WorkerPermit::acquire() } else { None };
            if let Some(permit) = worker_permit {
            std::thread::spawn(move || {
                let _permit = permit;
                let dir = std::path::Path::new(&worker_align_path);
                let mut aligner = std::panic::catch_unwind(|| reader_align::Wav2VecAligner::load(
                    dir.join("model_int8.onnx"), dir.join("vocab.json"))).ok().and_then(Result::ok);
                while let Some((slot, pcm, words, chapter, sentence_index, source_offset, sentence)) =
                    align_worker::receive(&receiver, &worker_alive, &worker_allowed)
                {
                    let aligned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| aligner.as_mut().and_then(|aligner| {
                        if words.is_empty() { return None; }
                        let result = if pcm.len() <= 24_000 * 20 {
                            aligner.align_24khz(&pcm, &words)
                        } else {
                            reader_align::windowed_experiment::run(aligner, &pcm, &words, true, ||
                                !worker_alive.load(Ordering::Acquire) || !worker_allowed.load(Ordering::Acquire))
                                .map(|output| output.words)
                        };
                        result.and_then(|words| reader_align::merge_display_intervals(&words)).ok()
                    }))).ok().flatten();
                    // The queue's Begin event supplies the absolute frame offset.
                    // Never publish into an unregistered or cancelled session.
                    // An ahead-of-playback Begin can legitimately sit behind
                    // queued PCM. Permit longer registration in the lookahead
                    // experiment, while retaining a bounded fallback.
                    #[cfg(feature = "benchmark-phonon-lookahead-align")]
                    let registration_timeout = std::time::Duration::from_secs(12);
                    #[cfg(not(feature = "benchmark-phonon-lookahead-align"))]
                    let registration_timeout = std::time::Duration::from_secs(2);
                    let _ = deferred_align_gate::wait_for_registration(&slot, &worker_alive,
                        &worker_allowed, registration_timeout);
                    let registered = worker_gate.resolve_wait(&slot, &worker_alive, &worker_allowed);
                    let mut published = 0usize;
                    if let Some(start) = registered {
                        if worker_alive.load(Ordering::Acquire) && worker_allowed.load(Ordering::Acquire) {
                            #[cfg(feature = "benchmark-phonon-startup-align")]
                            let startup_handled = if worker_startup.is_waiting(&slot) {
                                // Prepare the result without holding the timeline or startup
                                // lock. The gate then linearizes a short commit with timeout.
                                let mut prepared = startup_words(aligned.as_deref(), chapter, source_offset,
                                    &sentence, pcm.len(), rate);
                                if let Ok(mut shared) = worker_timeline.lock() {
                                    worker_startup.complete(&slot, || {
                                        let index = shared.segments.iter().position(|segment| segment.start == 0
                                            && segment.end == pcm.len() as u64 && segment.chapter == chapter
                                            && segment.sentence == sentence_index);
                                        if start != 0 || !deferred_align_gate::may_publish(&worker_alive, &worker_allowed, index.is_some()) {
                                            return false;
                                        }
                                        if let (Some(index), Some(words)) = (index, prepared.take()) {
                                            published = words.len();
                                            shared.words.extend(words);
                                            shared.segments[index].warning = Some("Experimental word timing may be inaccurate.");
                                            true
                                        } else {
                                            if let Some(index) = index { shared.segments[index].warning = Some(PHONON_ALIGNMENT_WARNING); }
                                            false
                                        }
                                    }).is_some()
                                } else {
                                    worker_startup.complete(&slot, || false).is_some()
                                }
                            } else { false };
                            #[cfg(not(feature = "benchmark-phonon-startup-align"))]
                            let startup_handled = false;
                            if !startup_handled {
                            // A registered segment can precede AudioTrack startup.
                            // Wait off-lock for a qualified clock, bounded so this
                            // optional worker cannot hold its slot indefinitely.
                            let ready = aligned.as_ref().is_some_and(|words| !words.is_empty())
                                && deferred_align_gate::wait_for_clock(&worker_alive, &worker_allowed,
                                    std::time::Duration::from_secs(2), || position_frames_for_job(job_id));
                            // Never reuse the earlier observation: the output may
                            // have advanced, failed, or been replaced while waiting.
                            let frame = ready.then(|| position_frames_for_job(job_id)).flatten().filter(|frame| *frame > 0);
                            if let Ok(mut shared) = worker_timeline.lock() {
                                let segment = shared.segments.iter().position(|segment| segment.start == start
                                    && segment.chapter == chapter && segment.sentence == sentence_index);
                                if deferred_align_gate::may_publish(&worker_alive, &worker_allowed, segment.is_some()) {
                                    if let Some(index) = segment {
                                        let end = shared.segments[index].end;
                                        let mut previous = 0u64;
                                        let mut result = Vec::new();
                                        let mut valid = true;
                                        for word in aligned.as_deref().unwrap_or_default() {
                                            let a = (word.start_seconds * rate as f64).round();
                                            let b = (word.end_seconds * rate as f64).round();
                                            if !a.is_finite() || !b.is_finite() || a < 0. || b < 0.
                                                || a > u64::MAX as f64 || b > u64::MAX as f64
                                                || word.source.start >= word.source.end || word.source.end > sentence.len()
                                                || !sentence.is_char_boundary(word.source.start) || !sentence.is_char_boundary(word.source.end)
                                                || (a as u64) < previous || (b as u64) > pcm.len() as u64 || a >= b {
                                                valid = false; break;
                                            }
                                            previous = b as u64;
                                            let Some(source_start) = source_offset.checked_add(word.source.start) else { valid = false; break; };
                                            let Some(source_end) = source_offset.checked_add(word.source.end) else { valid = false; break; };
                                            if let Some((start, end)) = frame.and_then(|frame| deferred_align_gate::future_interval(a as u64, b as u64, start, end, frame)) {
                                                result.push(TimedWord { chapter, start, end, source: source_start..source_end, timing_source: crate::highlight_transition::TimingSource::Alignment });
                                            }
                                        }
                                        if valid && !result.is_empty() {
                                            published = result.len();
                                            shared.words.extend(result);
                                            shared.words.sort_by_key(|word| word.start);
                                            shared.segments[index].warning = Some("Experimental word timing may be inaccurate.");
                                        } else {
                                            shared.segments[index].warning = Some(PHONON_ALIGNMENT_WARNING);
                                        }
                                    }
                                }
                            }
                            }
                        }
                    }
                    if let Some(id) = worker_run.as_deref() {
                        crate::benchmark::emit_repeated_for(id, "deferred_alignment_complete", serde_json::json!({"published_words":published}));
                    }
                    worker_gate.release(&slot);
                }
            });
            } else {
                // A previous session's nonpreemptible call is still running.
                // Close immediately so a request cannot be falsely marked pending.
                drop(receiver);
            }
            sender
        };
        #[cfg(feature = "benchmark-lazy-align")]
        let producer_align_path = paths.align.clone();
        #[cfg(feature = "benchmark-lazy-align")]
        let producer_timeline = timeline.clone();
        #[cfg(feature = "benchmark-sentence-stage")]
        let tx = {
            // Zero buffered requests: at most one staged sentence exists.
            let (stage_tx, stage_rx) = sync_channel(0);
            let stage_alive = alive.clone();
            let stage_allowed = producer_running.clone();
            scope.spawn(move || sentence_stage::forward(stage_rx, tx, &stage_alive, &stage_allowed));
            stage_tx
        };
        #[cfg(feature = "reader-prefetch-stage")]
        let tx = {
            #[cfg(feature = "reader-spooled-prefetch")]
            let spooled = paths.prefetch_cache.as_ref()
                .and_then(|(directory, limit)| prefetch_stage::spooled_channel(
                    std::path::Path::new(directory), 8 * 1024 * 1024, (*limit).min(128 * 1024 * 1024), 8 * 1024 * 1024).ok());
            #[cfg(all(feature = "reader-spooled-prefetch", feature = "benchmark"))]
            emit_playback_event!("prefetch_spool_ready", serde_json::json!({
                "active": spooled.is_some(),
                "disk_budget": if spooled.is_some() { paths.prefetch_cache.as_ref().map(|(_, limit)| *limit) } else { None }
            }));
            #[cfg(feature = "reader-spooled-prefetch")]
            let (stage_tx, stage_rx) = spooled.unwrap_or_else(|| prefetch_stage::channel(8 * 1024 * 1024));
            #[cfg(not(feature = "reader-spooled-prefetch"))]
            let (stage_tx, stage_rx) = prefetch_stage::channel(8 * 1024 * 1024);
            let stage_alive = alive.clone();
            let stage_allowed = producer_running.clone();
            let stage_timeline = timeline.clone();
            #[cfg(all(feature = "reader-spooled-prefetch", feature = "benchmark"))]
            let spool_stats = prefetch_stage::stats_handle(&stage_rx);
            scope.spawn(move || {
                prefetch_stage::forward(stage_rx, &stage_alive, &stage_allowed,
                |metadata: &SentenceMetadata| (metadata.1, metadata.2),
                |metadata, pcm| {
                    let key = (metadata.1, metadata.2);
                    let began = std::cell::Cell::new(false);
                    let ok = pcm_queue::sentence_observed(&tx, metadata, pcm, &stage_alive, || began.set(true));
                    if !ok { if let Ok(mut state) = stage_timeline.lock() { state.queue.abandon(key); } }
                    if ok { prefetch_stage::OutputResult::Complete }
                    else if began.get() { prefetch_stage::OutputResult::FailedAfterBegin }
                    else { prefetch_stage::OutputResult::FailedBeforeBegin }
                },
                |error| { let _ = pcm_queue::error(&tx, error, &stage_alive); },
                |key| { if let Ok(mut shared) = stage_timeline.lock() {
                    #[cfg(feature = "diagnostic-queue-audit")]
                    log::info!("queue_audit drop job={job_id} chapter={} sentence={}", key.0, key.1);
                    shared.queue.abandon(key); shared.queue.delivered(key);
                } });
                #[cfg(all(feature = "reader-spooled-prefetch", feature = "benchmark"))]
                {
                    let stats = spool_stats.snapshot();
                    emit_playback_event!("prefetch_spool_summary", serde_json::json!({
                        "disk_accepted": stats.disk, "memory_accepted": stats.memory,
                        "spool_declined": stats.declined, "oversized_bypass": stats.bypassed,
                        "read_errors": stats.read_errors
                    }));
                }
            });
            stage_tx
        };
        #[cfg(feature = "benchmark-cold-align-overlap")]
        let (align_requests, align_responses) = {
            type Request = (Vec<f32>, Vec<reader_align::SpokenWord>);
            type Response = (Vec<f32>, Option<Result<Vec<reader_align::DisplayWordAlignment>, String>>);
            let (request_tx, request_rx) = sync_channel::<Request>(1);
            let (response_tx, response_rx) = sync_channel::<Response>(1);
            if voice == Voice::Phonon {
                let worker_alive = alive.clone();
                let worker_allowed = producer_running.clone();
                let worker_timeline = timeline.clone();
                let worker_align_path = paths.align.clone();
                scope.spawn(move || {
                    if !worker_alive.load(Ordering::Acquire) || !worker_allowed.load(Ordering::Acquire) { return; }
                    emit_playback_event!("experimental_aligner_load_start", serde_json::json!({}));
                    let mut guard = ALIGNER.lock().ok();
                    let dir = std::path::Path::new(&worker_align_path);
                    let files = [dir.join("model_int8.onnx"), dir.join("vocab.json")];
                    let loaded = match guard.as_mut() {
                        Some(cache) => model_cache::ModelKey::inspect(&files)
                            .map_err(|e| e.to_string())
                            .and_then(|key| cache.get_or_try_load(key, || {
                                if !files.iter().all(|path| path.is_file()) {
                                    return Err("alignment model is missing".into());
                                }
                                reader_align::Wav2VecAligner::load(&files[0], &files[1]).map_err(|e| e.to_string())
                            })),
                        None => Err("alignment engine unavailable".into()),
                    };
                    if !worker_alive.load(Ordering::Acquire) || !worker_allowed.load(Ordering::Acquire) { return; }
                    let mut aligner = match loaded {
                        Ok(aligner) => Some(aligner),
                        Err(reason) => {
                            log::warn!("Phonon word alignment unavailable: {reason}");
                            if let Ok(mut shared) = worker_timeline.lock() {
                                shared.warning = Some("Word highlighting unavailable. Try reinstalling the Phonon voice to update its alignment model.".into());
                            }
                            None
                        }
                    };
                    emit_playback_event!("experimental_aligner_load_complete", serde_json::json!({"available": aligner.is_some()}));
                    while let Some((pcm, words)) = align_worker::receive(&request_rx, &worker_alive, &worker_allowed) {
                        let aligned = aligner.as_deref_mut().map(|aligner| {
                            if words.is_empty() { return Err("Unsupported spoken text".into()); }
                            aligner.align_24khz(&pcm, &words)
                                .and_then(|words| reader_align::merge_display_intervals(&words))
                                .map_err(|e| e.to_string())
                        });
                        if !align_worker::send(&response_tx, (pcm, aligned), &worker_alive, &worker_allowed) { break; }
                    }
                });
            }
            (request_tx, response_rx)
        };
        #[cfg(feature = "benchmark-phonon-pipeline")]
        let pipeline_requests = {
            type Job = (Vec<f32>, Vec<reader_align::SpokenWord>, usize, usize, usize, String, usize);
            let (pipeline_tx, pipeline_rx) = sync_channel::<Result<Job, String>>(0);
            let worker_tx = tx.clone();
            let worker_alive = alive.clone();
            let worker_allowed = producer_running.clone();
            #[cfg(feature = "benchmark-pipeline-first-write")]
            let worker_done = pipeline_worker_done.clone();
            #[cfg(feature = "benchmark-sentence-trace")]
            let worker_trace_run_id = trace_run_id.clone();
            scope.spawn(move || {
                #[cfg(feature = "benchmark-pipeline-first-write")]
                let _finish = align_worker::FinishFlag(&worker_done);
                while let Some(job) = align_worker::receive(&pipeline_rx, &worker_alive, &worker_allowed) {
                    let (pcm, words, chapter, sentence_index, source_offset, sentence, _trace_index) = match job {
                        Ok(job) => job,
                        Err(error) => { let _ = pcm_queue::error(&worker_tx, error, &worker_alive); break; }
                    };
                    #[cfg(feature = "benchmark-sentence-trace")]
                    if let Some(id) = worker_trace_run_id.as_deref() { crate::benchmark::trace_sentence(id, "alignment_start", _trace_index, serde_json::json!({})); }
                    let aligned = aligner.as_deref_mut().map(|aligner| if words.is_empty() {
                        Err("Unsupported spoken text".into())
                    } else {
                        aligner.align_24khz(&pcm, &words).and_then(|aligned| reader_align::merge_display_intervals(&aligned)).map_err(|e| e.to_string())
                    });
                    if !worker_alive.load(Ordering::Acquire) || !worker_allowed.load(Ordering::Acquire) { break; }
                    let alignment_available = aligned.is_some();
                    let alignment_outcome = match &aligned {
                        None => "unavailable",
                        Some(Ok(_)) => "ok",
                        Some(Err(_)) if words.is_empty() => "unsupported_transcript",
                        Some(Err(_)) => "alignment_error",
                    };
                    #[allow(unused_mut)]
                    let (mut timings, mut warning): (Vec<TimedWord>, Option<&'static str>) = match aligned {
                        Some(Ok(words)) => (words.into_iter().map(|word| TimedWord {
                            chapter, start: (word.start_seconds * rate as f64).round() as u64,
                            end: (word.end_seconds * rate as f64).round() as u64,
                            source: source_offset + word.source.start..source_offset + word.source.end,
                            timing_source: crate::highlight_transition::TimingSource::Alignment,
                        }).collect(), None),
                        Some(Err(_)) => {
                            log::warn!("Phonon sentence alignment failed");
                            (Vec::new(), Some(PHONON_ALIGNMENT_WARNING))
                        },
                        None => (Vec::new(), None),
                    };
                    let valid_ranges = crate::cache_timings::valid(&sentence, source_offset, pcm.len(),
                        timings.iter().map(|word| (word.source.clone(), word.start, word.end)));
                    // All pipeline variants must apply the production timing
                    // invariants before sending metadata to the output.
                    if !valid_ranges { timings.clear(); warning = Some(PHONON_ALIGNMENT_WARNING); }
                    let report = serde_json::json!({
                        "model":bench_model, "available":alignment_available, "outcome":alignment_outcome,
                        "spoken_word_count":words.len(), "pcm_frames":pcm.len(),
                        "word_count":timings.len(), "valid_ranges":valid_ranges,
                        "words":timings.iter().map(|word| serde_json::json!({
                            "source_start":word.source.start.checked_sub(source_offset),
                            "source_end":word.source.end.checked_sub(source_offset),
                            "sample_start":word.start, "sample_end":word.end
                        })).collect::<Vec<_>>()
                    });
                    #[cfg(feature = "benchmark-sentence-trace")]
                    if let Some(id) = worker_trace_run_id.as_deref() {
                        crate::benchmark::trace_sentence(id, "alignment_complete", _trace_index, serde_json::json!({
                            "model":bench_model, "available":alignment_available, "outcome":alignment_outcome,
                            "spoken_word_count":words.len(), "pcm_frames":pcm.len(),
                            "word_count":timings.len(), "valid_ranges":valid_ranges
                        }));
                    }
                    emit_playback_event!("alignment_complete", report);
                    if !pcm_queue::sentence(&worker_tx, (timings, chapter, sentence_index, warning), &pcm, &worker_alive) { break; }
                }
            });
            pipeline_tx
        };
        #[cfg(all(feature = "benchmark-sentence-trace", not(feature = "benchmark-phonon-pipeline"), not(feature = "benchmark-cold-align-overlap")))]
        let producer_trace_run_id = trace_run_id.clone();
        #[cfg(feature = "benchmark-phonon-deferred-windowed")]
        let producer_deferred_gate = deferred_gate.clone();
        let queue_timeline = timeline.clone();
        scope.spawn(move || {
            #[cfg(feature = "benchmark-pipeline-first-write")]
            let mut await_first_write = true;
            macro_rules! queue_sentence {
                ($metadata:expr, $pcm:expr, $slot:expr) => {{
                    let metadata = $metadata;
                    let key = (metadata.1, metadata.2);
                    if let Ok(mut state) = queue_timeline.lock() {
                        #[cfg(feature = "diagnostic-queue-audit")]
                        log::info!("queue_audit add job={job_id} chapter={} sentence={} whole=false", key.0, key.1);
                        state.queue.queueing(key);
                    }
                    #[cfg(feature = "benchmark-phonon-deferred-windowed")]
                    let sent = pcm_queue::sentence(&tx, (metadata, $slot), &$pcm, &producer_alive);
                    if !sent { if let Ok(mut state) = queue_timeline.lock() {
                        #[cfg(feature = "diagnostic-queue-audit")]
                        log::info!("queue_audit drop job={job_id} chapter={} sentence={}", key.0, key.1);
                        state.queue.abandon(key); state.queue.delivered(key);
                    } }
                    sent
                }};
                ($metadata:expr, $pcm:expr) => {{
                    queue_sentence!($metadata, $pcm; false)
                }};
                ($metadata:expr, $pcm:expr; $whole:expr) => {{
                    queue_sentence!($metadata, $pcm; $whole, $whole).0
                }};
                ($metadata:expr, $pcm:expr; $whole:expr, $terminal:expr) => {{
                    let mut metadata: SentenceMetadata = $metadata;
                    let mut pcm = $pcm;
                    #[cfg(feature = "experimental-chapter-sleep-gate")]
                    let chapter_silence = if $terminal && $whole && metadata.3.is_none() {
                        use crate::highlight_transition::TimingSource;
                        let quiet_limit = match (voice, metadata.0.last().map(|word| word.timing_source)) {
                            (Voice::Leokani, Some(TimingSource::Model)) => Some(1e-6),
                            (voice, Some(_)) if voice.is_waveform() => Some(reader_tts::paradee::QUIET_WAVEFORM_THRESHOLD),
                            _ => None,
                        };
                        quiet_limit.filter(|_| producer_book.chapters.get(metadata.1).is_some_and(|chapter|
                                metadata.2 + 1 == chapter.sentences.len())
                            && producer_book.chapters.iter().skip(metadata.1 + 1)
                                .any(|chapter| chapter.linear && !chapter.sentences.is_empty()))
                        .map_or(0, |quiet_limit| {
                            let protected_end = metadata.0.iter().map(|word| word.end).max().unwrap_or(0);
                            crate::chapter_sleep_gate::replaceable_chapter_silence(&pcm, protected_end, rate, quiet_limit)
                        })
                    } else { 0 };
                    // Apply to the playback metadata, so existing cached PCM
                    // and newly synthesized PCM use the same display rule.
                    if $terminal && voice == Voice::Leokani && metadata.3.is_none() {
                        if let Some(word) = metadata.0.last_mut().filter(|word|
                            word.timing_source == crate::highlight_transition::TimingSource::Model) {
                            if producer_book.chapters.get(metadata.1).is_some_and(|chapter|
                                reader_epub::speech_cursor::continues_paragraph(chapter, metadata.2)) {
                                let end = reader_audio::sentence_pause::compact_quiet_tail(&pcm, word.end, rate);
                                pcm.truncate(end);
                            }
                            word.end = reader_audio::terminal_highlight::terminal_highlight_end(&pcm, word.start..word.end, rate);
                        }
                    }
                    let key = (metadata.1, metadata.2);
                    let frames = pcm.len() as u64;
                    if let Ok(mut state) = queue_timeline.lock() {
                        #[cfg(feature = "experimental-chapter-sleep-gate")]
                        if chapter_silence > 0 { state.chapter_silence.insert(key, chapter_silence); }
                        #[cfg(feature = "diagnostic-queue-audit")]
                        log::info!("queue_audit add job={job_id} chapter={} sentence={} whole={}", key.0, key.1, $whole);
                        if $whole {
                            let timed = !metadata.0.is_empty() && metadata.3.is_none();
                            let aligned = timed && metadata.0.iter().all(|word|
                                word.timing_source == crate::highlight_transition::TimingSource::Alignment);
                            state.queue.queueing_whole(key, timed, aligned);
                        }
                        else { state.queue.queueing(key); }
                    }
                    #[cfg(feature = "benchmark-sentence-stage")]
                    let sent = sentence_stage::sentence(&tx, metadata, pcm, &producer_alive, &producer_allowed);
                    #[cfg(feature = "reader-prefetch-stage")]
                    let sent = {
                        let metadata_bytes = metadata.0.capacity().checked_mul(std::mem::size_of::<TimedWord>())
                            .and_then(|n| n.checked_add(std::mem::size_of_val(&metadata))).unwrap_or(usize::MAX);
                        prefetch_stage::sentence(&tx, metadata, pcm, metadata_bytes, &producer_alive, &producer_allowed)
                    };
                    #[cfg(feature = "benchmark-phonon-deferred-windowed")]
                    let sent = pcm_queue::sentence(&tx, (metadata, None), &pcm, &producer_alive);
                    #[cfg(not(any(feature = "benchmark-sentence-stage", feature = "reader-prefetch-stage", feature = "benchmark-phonon-deferred-windowed")))]
                    let sent = pcm_queue::sentence(&tx, metadata, &pcm, &producer_alive);
                    if !sent { if let Ok(mut state) = queue_timeline.lock() {
                        #[cfg(feature = "diagnostic-queue-audit")]
                        log::info!("queue_audit drop job={job_id} chapter={} sentence={}", key.0, key.1);
                        state.queue.abandon(key); state.queue.delivered(key);
                    } }
                    (sent, frames)
                }};
            }
            macro_rules! queue_error {
                ($error:expr) => {{
                    // Error delivery can itself wait behind buffered audio.
                    // Do not report synthesis as still running during that wait.
                    if let Ok(mut state) = queue_timeline.lock() { state.queue.clear_preparing(); }
                    #[cfg(feature = "benchmark-sentence-stage")]
                    { sentence_stage::error(&tx, $error, &producer_alive, &producer_allowed) }
                    #[cfg(feature = "reader-prefetch-stage")]
                    { prefetch_stage::error(&tx, $error, &producer_alive, &producer_allowed) }
                    #[cfg(not(any(feature = "benchmark-sentence-stage", feature = "reader-prefetch-stage")))]
                    { pcm_queue::error(&tx, $error, &producer_alive) }
                }};
            }
            #[cfg(narrator_fast_cached_start)]
            let early_count = {
                // A miss stops the bounded prefix so normal production
                // resumes at exactly the first missing sentence.
                let identity = (|| {
                    if voice == Voice::Sky && !cfg!(narrator_sky_early_cached_start) { return None; }
                    if voice != Voice::Sky && !cfg!(feature = "experimental-leokani-early-cache") { return None; }
                    if voice != Voice::Sky && voice != Voice::Leokani { return None; }
                    let voice_key = Arc::new(voice_key(voice, &paths).ok()?);
                    let files = [std::path::Path::new(&paths.align).join("model_int8.onnx"),
                        std::path::Path::new(&paths.align).join("vocab.json")];
                    let missing = !files.iter().all(|file| file.is_file());
                    let alignment = if voice.forced_alignment() && precise_word_timing && !missing {
                        Some(model_cache::ModelKey::inspect(&files).ok()?)
                    } else { None };
                    Some((voice_key, alignment, missing))
                })();
                let mut count = 0usize;
                // Nothing may reach the output until the whole remaining
                // narration is verified. A partial prefix can drain while
                // another worker still owns the voice lock (including when
                // the first two cached sentences are very short).
                // Bound additional PCM copies while checking the prefix.
                let mut staged = Vec::new();
                let mut staged_bytes = 0usize;
                const EARLY_STAGING_PCM_LIMIT: usize = 8 * 1024 * 1024;
                if let Some((voice_key, alignment, missing)) = identity {
                    #[cfg(all(feature = "experimental-leokani-verified-early-cache", feature = "diagnostic-preload-timing"))]
                    let verifier_started = std::time::Instant::now();
                    #[cfg(feature = "experimental-leokani-verified-early-cache")]
                    let verify_prefix = voice == Voice::Leokani
                        && matches!(PLAYBACK.try_lock(), Err(std::sync::TryLockError::WouldBlock))
                        && reader_epub::speech_cursor::SpeechCursor::new(&producer_book, start_chapter, start_sentence)
                            .next().is_some_and(|item| {
                                let book = Arc::downgrade(&producer_book);
                                SENTENCE_CACHE.lock().ok().is_some_and(|cache| cache.keys().any(|key|
                                    key.book.ptr_eq(&book) && key.voice == voice_key && key.chapter == item.chapter
                                        && key.sentence == item.sentence && matches!(&key.input,
                                            SentenceCacheInput::Leokani { speed_percent, .. } if *speed_percent == generation_speed_percent)))
                            });
                    #[cfg(feature = "experimental-leokani-verified-early-cache")]
                    let mut verifier = if verify_prefix && producer_alive.load(Ordering::Acquire)
                        && producer_allowed.load(Ordering::Acquire) {
                        // Independent frontend ownership lets a retained prefix
                        // be checked while the preloader owns the speech model.
                        // Its temporary model sessions increase peak memory.
                        let espeak = reader_tts::espeak::Espeak::load(
                            &paths.espeak, Some(std::path::Path::new(&paths.espeak_data))).ok();
                        espeak.and_then(|espeak| {
                            #[cfg(feature = "diagnostic-early-verifier-pause")]
                            {
                                log::info!("early_cache verifier_before_context job={job_id}");
                                std::thread::sleep(std::time::Duration::from_secs(2));
                            }
                            // A stop or replacement may arrive while eSpeak is
                            // loading. Do not open the extra ONNX sessions for
                            // a producer that can no longer emit audio.
                            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) {
                                #[cfg(feature = "diagnostic-early-verifier-pause")]
                                log::info!("early_cache verifier_cancelled_before_context job={job_id}");
                                return None;
                            }
                            let contextual = reader_tts::g2p_context::ContextG2p::load(
                                std::path::Path::new(&paths.leokani).join("g2p")).ok();
                            Some((espeak, contextual))
                        })
                    } else { None };
                    #[cfg(all(feature = "experimental-leokani-verified-early-cache", feature = "diagnostic-preload-timing"))]
                    if voice == Voice::Leokani {
                        log::info!("early_cache verifier_ready candidate={} available={} contextual={} elapsed_ms={}",
                            verify_prefix, verifier.is_some(), verifier.as_ref().is_some_and(|(_, contextual)| contextual.is_some()),
                            verifier_started.elapsed().as_millis());
                    }
                    let cursor = reader_epub::speech_cursor::SpeechCursor::new(&producer_book, start_chapter, start_sentence);
                    for item in cursor.take(16) {
                        if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { return; }
                        let position = (item.chapter, item.sentence);
                        let key = if voice == Voice::Sky {
                            Some(SentenceCacheKey { book: Arc::downgrade(&producer_book), voice: voice_key.clone(),
                                chapter: item.chapter, sentence: item.sentence,
                                input: SentenceCacheInput::Sky { speed_percent: generation_speed_percent, aligner: alignment.clone() } })
                        } else {
                            #[cfg(feature = "experimental-leokani-early-cache")]
                            {
                                #[cfg(feature = "experimental-leokani-verified-early-cache")]
                                {
                                    verifier.as_mut().and_then(|(espeak, contextual)| {
                                        let p = reader_tts::espeak::phonemize_prefer_context(contextual.as_mut(), espeak, item.text).ok()?;
                                        // Files can change during frontend initialization; never
                                        // match an entry against an outdated file identity.
                                        if self::voice_key(Voice::Leokani, &paths).ok().as_ref() != Some(voice_key.as_ref()) { return None; }
                                        Some(SentenceCacheKey { book: Arc::downgrade(&producer_book), voice: voice_key.clone(),
                                            chapter: item.chapter, sentence: item.sentence,
                                            input: SentenceCacheInput::Leokani { phonemes: p.phonemes,
                                                provenance: p.provenance, provenance_complete: p.provenance_complete,
                                                speed_percent: generation_speed_percent } })
                                    })
                                }
                                #[cfg(not(feature = "experimental-leokani-verified-early-cache"))]
                                {
                                let book = Arc::downgrade(&producer_book);
                                SENTENCE_CACHE.lock().ok().and_then(|cache| cache.unique_key(|key|
                                    key.book.ptr_eq(&book) && key.voice == voice_key && key.chapter == item.chapter
                                        && key.sentence == item.sentence && matches!(&key.input,
                                            SentenceCacheInput::Leokani { speed_percent, .. } if *speed_percent == generation_speed_percent)))
                                }
                            }
                            #[cfg(not(feature = "experimental-leokani-early-cache"))]
                            { None }
                        };
                        let Some(key) = key else { break; };
                        let cached = SENTENCE_CACHE.lock().ok().and_then(|mut cache| cache.get(&key)
                            .filter(|entry| model_rate::cache_compatible(entry.sample_rate, rate)).cloned());
                        let Some(cached) = cached.and_then(|entry| entry.materialize(&key, &producer_alive, &producer_allowed)) else { break; };
                        #[cfg(feature = "experimental-leokani-early-cache")]
                        if voice == Voice::Leokani {
                            let incomplete = cached.warning == leokani_warning::message(false, true);
                            if (cached.warning.is_some() && !incomplete)
                                || !crate::cache_timings::valid_pcm(&cached.pcm)
                                || !crate::cache_timings::valid_for_cache(item.text, item.source_offset, cached.pcm.len(),
                                    incomplete && cached.words.is_empty(),
                                    cached.words.iter().map(|word| (word.source.clone(), word.start, word.end))) { break; }
                        }
                        let warning = cached.warning.or_else(|| (voice.forced_alignment() && precise_word_timing && missing)
                            .then_some(crate::playback_status::WORD_TIMING_UNAVAILABLE));
                        let Some(bytes) = cached.pcm.len().checked_mul(std::mem::size_of::<f32>())
                            .and_then(|bytes| staged_bytes.checked_add(bytes)) else { break; };
                        if bytes > EARLY_STAGING_PCM_LIMIT { break; }
                        staged_bytes = bytes;
                        staged.push((position, cached, warning));
                    }
                    let complete = !staged.is_empty() && reader_epub::speech_cursor::SpeechCursor::new(
                        &producer_book, start_chapter, start_sentence).nth(staged.len()).is_none();
                    if complete {
                        if let Ok(mut state) = queue_timeline.lock() {
                            state.cache_voice = Some(voice_key.clone());
                            state.cache_alignment = Some(alignment.clone().map(Arc::new));
                            state.cache_generation_speed = generation_speed_percent;
                            state.cache_identity_ready = true;
                        }
                        for (position, cached, warning) in staged {
                            if let Ok(mut state) = queue_timeline.lock() {
                                state.queue.plan_after(position, producer_book.chapters[position.0].sentences.len());
                            }
                            #[cfg(feature = "diagnostic-preload-timing")]
                            log::info!("early_cache cached_queued job={job_id} chapter={} sentence={} words={}", position.0, position.1, cached.words.len());
                            #[cfg(feature = "diagnostic-cached-output-digest")]
                            if voice == Voice::Leokani { log_cached_output(position.0, position.1, &cached); }
                            if !queue_sentence!((cached.words, position.0, position.1, warning), cached.pcm; true) { return; }
                            count += 1;
                        }
                    }
                }
                count
            };
            #[cfg(narrator_fast_cached_start)]
            if early_count > 0 && reader_epub::speech_cursor::SpeechCursor::new(
                &producer_book, start_chapter, start_sentence).nth(early_count).is_none() {
                // The bounded cached prefix contains the entire remaining
                // narration. Closing the producer lets the queue drain and
                // complete without waiting for an unrelated voice owner.
                if let Ok(mut state) = queue_timeline.lock() { state.queue.clear_preparing(); }
                #[cfg(feature = "diagnostic-preload-timing")]
                log::info!("early_cache all_remaining_queued job={job_id} sentences={early_count}");
                return;
            }
            #[cfg(narrator_fast_cached_start)]
            let Some(mut guard) = cancellable_lock::acquire(&PLAYBACK, &producer_alive, |duration| {
                matches!(producer_cancelled.recv_timeout(duration), Err(flume::RecvTimeoutError::Timeout))
            }).unwrap_or_else(|_| {
                let _ = queue_error!("audio engine lock poisoned".to_string());
                None
            }) else { return; };
            #[cfg(narrator_fast_cached_start)]
            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { return; }
            #[cfg(all(narrator_fast_cached_start, feature = "diagnostic-preload-timing"))]
            log::info!("early_cache voice_acquired job={job_id}");
            #[cfg(narrator_fast_cached_start)]
            let mut align_guard = ALIGNER.lock().ok();
            #[cfg(narrator_fast_cached_start)]
            if voice == Voice::Leokani || !precise_word_timing {
                if let Some(cache) = align_guard.as_mut() { cache.clear(); }
            }
            #[cfg(narrator_fast_cached_start)]
            let key = match voice_key(voice, &paths) {
                Ok(key) => key, Err(error) => { let _ = queue_error!(error); return; }
            };
            #[cfg(narrator_fast_cached_start)]
            let cache_voice_key = Arc::new(key.clone());
            #[cfg(narrator_fast_cached_start)]
            if let Ok(mut shared) = queue_timeline.lock() {
                shared.cache_voice = Some(cache_voice_key.clone());
                shared.cache_generation_speed = generation_speed_percent;
            }
            #[cfg(narrator_fast_cached_start)]
            let voice_engine = match guard.get_or_try_load(key, || load_voice_engine(voice, &paths, |stage| {
                if let Ok(mut shared) = queue_timeline.lock() { shared.voice_loading = stage; }
            })) {
                Ok(engine) => engine, Err(error) => { let _ = queue_error!(error); return; }
            };
            #[cfg(narrator_fast_cached_start)]
            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { return; }
            #[cfg(narrator_fast_cached_start)]
            if let Err(error) = model_rate::validate(voice_engine.sample_rate()) { let _ = queue_error!(error); return; }
            #[cfg(narrator_fast_cached_start)]
            let mut phonon_alignment_cache_key = None;
            #[cfg(narrator_fast_cached_start)]
            let mut aligner = if voice.forced_alignment() && precise_word_timing {
                let dir = std::path::Path::new(&paths.align);
                let files = [dir.join("model_int8.onnx"), dir.join("vocab.json")];
                let result = match align_guard.as_mut() {
                    Some(cache) => model_cache::ModelKey::inspect(&files).map_err(|e| e.to_string()).and_then(|key| {
                        let cached_key = key.clone();
                        let aligner = cache.get_or_try_load(key, || {
                            if !files.iter().all(|path| path.is_file()) { return Err("alignment model is missing".into()); }
                            reader_align::Wav2VecAligner::load(&files[0], &files[1]).map_err(|e| e.to_string())
                        })?;
                        phonon_alignment_cache_key = Some(cached_key);
                        Ok(aligner)
                    }),
                    None => Err("alignment engine unavailable".into()),
                };
                match result {
                    Ok(aligner) => Some(aligner),
                    Err(reason) => {
                        log::warn!("Word alignment unavailable: {reason}");
                        if let Ok(mut shared) = queue_timeline.lock() {
                            shared.warning = Some(crate::playback_status::WORD_TIMING_UNAVAILABLE.into());
                        }
                        None
                    }
                }
            } else {
                if voice == Voice::Phonon && !precise_word_timing {
                    if let Ok(mut shared) = queue_timeline.lock() { shared.warning = Some("Phonon word highlighting is off in settings.".into()); }
                }
                None
            };
            #[cfg(narrator_fast_cached_start)]
            let alignment_files_missing = !alignment_files_present(&paths.align);
            #[cfg(narrator_fast_cached_start)]
            if let Ok(mut shared) = queue_timeline.lock() {
                shared.cache_alignment = if !voice.forced_alignment() { None } else {
                    crate::sentence_cache::active_alignment_key(precise_word_timing, alignment_files_missing,
                        phonon_alignment_cache_key.as_ref()).map(|key| key.cloned().map(Arc::new))
                };
                shared.cache_identity_ready = true;
            }
            #[cfg(narrator_fast_cached_start)]
            let (engine, mut leokani, mut sky, mut waveform): (_, _, Option<&mut SkyEngine>, _) = match voice_engine {
                VoiceEngine::Phonon(engine) => (Some(&*engine), None, None, None),
                VoiceEngine::Leokani(engine) => {
                    if engine.contextual.is_none() {
                        engine.contextual = reader_tts::g2p_context::ContextG2p::load(
                            std::path::Path::new(&paths.leokani).join("g2p")).ok();
                    }
                    (None, Some(engine), None, None)
                }
                VoiceEngine::Sky(engine) => (None, None, Some(engine), None),
                VoiceEngine::Waveform(engine) => (None, None, None, Some(engine)),
            };
            // This benchmark-only serial path acquires the aligner only when a
            // mappable sentence actually needs it. The playback lock remains
            // held, preserving voice-before-aligner lock ordering.
            #[cfg(feature = "benchmark-lazy-align")]
            let mut lazy_align_guard = None;
            #[cfg(feature = "benchmark-lazy-align")]
            let mut lazy_align_state = lazy_align::State::Deferred;
            #[cfg(feature = "benchmark-lazy-align")]
            let mut lazy_align_key = None;
            #[cfg(feature = "benchmark")]
            let mut first_phonon_digest = true;
            let mut sentences = reader_epub::speech_cursor::SpeechCursor::new(&producer_book, start_chapter, start_sentence).enumerate().peekable();
            #[cfg(narrator_fast_cached_start)]
            for _ in 0..early_count { let _ = sentences.next(); }
            let mut failures = sentence_failure::Failures::default();
            #[cfg(feature = "benchmark-leokani-primed")]
            let mut deferred = None;
            #[cfg(feature = "benchmark-leokani-primed")]
            let mut priming = leokani_primed::Priming::default();
            #[cfg(feature = "benchmark-leokani-primed")]
            let mut observed_group = false;
            loop {
                #[cfg(feature = "benchmark-leokani-primed")]
                let (item, was_deferred) = match deferred.take() {
                    Some(item) => (Some(item), true),
                    None => (sentences.next(), false),
                };
                #[cfg(not(feature = "benchmark-leokani-primed"))]
                let item = sentences.next();
                let Some((_trace_index, item)) = item else { break; };
                let sentence=item.text; let source_offset=item.source_offset; let chapter=item.chapter; let sentence_index=item.sentence;
                if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                if let Ok(mut state) = queue_timeline.lock() {
                    #[cfg(not(feature = "benchmark-leokani-primed"))]
                    state.queue.plan_after((chapter, sentence_index), producer_book.chapters[chapter].sentences.len());
                    state.queue.preparing((chapter, sentence_index));
                }
                // Puts a short silence in place of a sentence that failed.
                // False when narration must end here instead.
                macro_rules! sentence_failed {
                    ($error:expr) => {{
                        let message: String = $error;
                        if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) {
                            false
                        } else if failures.failed(_trace_index, &message) == sentence_failure::Action::Skip {
                            log::warn!("Skipped chapter {} sentence {}, which could not be spoken: {message}",
                                chapter + 1, sentence_index + 1);
                            if let Ok(mut state) = queue_timeline.lock() { state.queue.mark_unspoken((chapter, sentence_index)); }
                            queue_sentence!((Vec::<TimedWord>::new(), chapter, sentence_index, Some(sentence_failure::WARNING)),
                                sentence_failure::pause(rate))
                        } else {
                            log::warn!("Stopped at chapter {} sentence {}: {message}", chapter + 1, sentence_index + 1);
                            let unpronounceable = message == "no pronounceable text";
                            if queue_error!(message) && unpronounceable {
                                if let Ok(mut state) = queue_timeline.lock() {
                                    state.unpronounceable_sentence = Some((chapter, sentence_index));
                                }
                            }
                            false
                        }
                    }};
                }
                // Debug-only integration fixture: exercise the real service,
                // bounded queue, JNI output and drain with less than one start
                // threshold. Never used without an active benchmark run.
                #[cfg(feature = "benchmark-short-stream")]
                if benchmark_run.is_some() && producer_book.title == "Narrator Synthetic Short Stream Probe" {
                    let pcm = vec![0.0f32; 1_000];
                    emit_playback_event!("synthesis_start", serde_json::json!({"synthetic":true}));
                    emit_playback_event!("first_pcm", serde_json::json!({"synthetic":true, "samples":pcm.len()}));
                    emit_playback_event!("synthesis_complete", serde_json::json!({"synthetic":true, "samples":pcm.len()}));
                    let _ = queue_sentence!((Vec::<TimedWord>::new(), chapter, sentence_index, None), pcm);
                    break;
                }
                #[cfg(feature = "experimental-sky")]
                if let Some(SkyEngine { tts, frontend }) = sky.as_deref_mut() {
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let cache_key = crate::sentence_cache::active_alignment_key(precise_word_timing,
                        alignment_files_missing, phonon_alignment_cache_key.as_ref().filter(|_| aligner.is_some()))
                        .map(|key| key.cloned()).map(|aligner| SentenceCacheKey {
                        book: Arc::downgrade(&producer_book), voice: cache_voice_key.clone(), chapter,
                        sentence: sentence_index, input: SentenceCacheInput::Sky { speed_percent: generation_speed_percent, aligner },
                    });
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let mut cache_generation = None;
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    if let Some(key) = cache_key.as_ref() {
                        if let Ok(mut cache) = SENTENCE_CACHE.lock() {
                            cache.retain(|key| key.book.strong_count() > 0);
                            let cached = cache.get(key).filter(|entry| model_rate::cache_compatible(entry.sample_rate, rate)).cloned();
                            cache_generation = Some(cache.generation());
                            drop(cache);
                            let cached = cached.and_then(|entry| entry.materialize(key, &producer_alive, &producer_allowed))
                                .or_else(|| cache_disk.as_ref()?.load(key, rate, sentence, source_offset, &producer_alive, &producer_allowed));
                            #[cfg(any(feature = "benchmark-sentence-cache", feature = "diagnostic-sky-cache"))]
                            log::info!("sentence_cache_lookup model=sky chapter={chapter} sentence={sentence_index} aligned_key={} hit={}",
                                matches!(&key.input, SentenceCacheInput::Sky { aligner: Some(_), .. }), cached.is_some());
                            if let Some(cached) = cached {
                                if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                                #[cfg(any(feature = "benchmark-sentence-cache", feature = "diagnostic-sky-cache"))]
                                log::info!("sentence_cache_hit model=sky chapter={chapter} sentence={sentence_index} words={}", cached.words.len());
                                #[cfg(feature = "benchmark-sentence-trace")]
                                if let Some(id) = producer_trace_run_id.as_deref() {
                                    crate::benchmark::trace_sentence(id, "sky_cache_hit", _trace_index,
                                        serde_json::json!({"chapter": chapter, "sentence": sentence_index, "frames": cached.pcm.len()}));
                                }
                                let warning = cached.warning.or_else(|| (precise_word_timing && aligner.is_none())
                                    .then_some(crate::playback_status::WORD_TIMING_UNAVAILABLE));
                                if !queue_sentence!((cached.words, chapter, sentence_index, warning), cached.pcm; true) { break; }
                                continue;
                            }
                        }
                    }
                    // Diagnostic only: use a staged graph's model timing for
                    // a single exactly preserved chunk. Any missing or invalid
                    // timing falls through to the ordinary Sky/CTC path.
                    #[cfg(feature = "benchmark-sky-model-timing")]
                    if precise_word_timing && tts.has_token_timing_output()
                        && reader_tts::sky_frontend::split_text(sentence, 280)
                            .is_ok_and(|chunks| chunks.len() == 1 && chunks[0] == sentence)
                    {
                        let started = std::time::Instant::now();
                        let preflight = frontend.phonemize_sky(sentence).ok().is_some_and(|phonemes|
                            reader_tts::sky_provenance::simple_provenance(sentence, &phonemes,
                                |part| frontend.phonemize_sky(part)).ok().flatten().is_some());
                        if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                        let candidate = if preflight {
                            let mut candidate = None;
                            let result = reader_tts::sky_timed_stream::stream_sky(
                                tts, sentence, generation_speed_percent as f64 / 100.,
                                |part| frontend.phonemize_sky(part),
                                || producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire),
                                |chunk| {
                                    if chunk.index == 0 && chunk.last && chunk.pcm.len() <= rate as usize * 20 {
                                        if let Some(words) = chunk.words {
                                            candidate = Some((chunk.pcm.to_vec(), words.to_vec()));
                                        }
                                    }
                                    true
                                });
                            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                            result.ok().filter(|complete| *complete).and(candidate).and_then(|(pcm, words)| {
                                let mapped = words.into_iter().map(|word| Some(TimedWord {
                                    chapter, start: u64::try_from(word.samples.start).ok()?,
                                    end: u64::try_from(word.samples.end).ok()?,
                                    source: source_offset.checked_add(word.source_bytes.start)?..source_offset.checked_add(word.source_bytes.end)?,
                                    timing_source: crate::highlight_transition::TimingSource::Model,
                                })).collect::<Option<Vec<_>>>()?;
                                crate::cache_timings::valid(sentence, source_offset, pcm.len(),
                                    mapped.iter().map(|word| (word.source.clone(), word.start, word.end)))
                                    .then_some((pcm, mapped))
                            })
                        } else { None };
                        if let Some(id) = producer_trace_run_id.as_deref() {
                            crate::benchmark::trace_sentence(id, "sky_model_timing_probe", _trace_index, serde_json::json!({
                                "chapter": chapter, "sentence": sentence_index, "preflight": preflight, "accepted": candidate.is_some(),
                                "elapsed_ms": started.elapsed().as_secs_f64() * 1000.,
                                "word_count": candidate.as_ref().map_or(0, |(_, words)| words.len()),
                            }));
                        }
                        if let Some((pcm, timings)) = candidate {
                            emit_playback_event!("first_pcm", serde_json::json!({"model":"sky-model-timing", "samples":pcm.len(), "sample_rate":rate}));
                            emit_playback_event!("synthesis_complete", serde_json::json!({"model":"sky-model-timing", "samples":pcm.len(), "sample_rate":rate}));
                            if !queue_sentence!((timings, chapter, sentence_index, None), pcm; true) { break; }
                            continue;
                        }
                    }
                    let mut stream = phonon_long_stream::LongStream::new(phonon_long_stream::ALIGN_LIMIT_FRAMES);
                    let mut stream_error = None;
                    #[cfg(feature = "benchmark-sentence-trace")]
                    let mut stream_frames = 0usize;
                    #[cfg(feature = "benchmark-sentence-trace")]
                    if let Some(id) = producer_trace_run_id.as_deref() {
                        crate::benchmark::trace_sentence(id, "sky_synthesis_start", _trace_index,
                            serde_json::json!({"chapter": chapter, "sentence": sentence_index}));
                    }
                    let result = tts.stream_text(sentence, generation_speed_percent as f64 / 100.,
                        |text| frontend.phonemize_sky(text),
                        || producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire),
                        |samples, _, _| {
                            #[cfg(feature = "benchmark-sentence-trace")]
                            { stream_frames = stream_frames.saturating_add(samples.len()); }
                            match stream.push_cancellable(samples,
                                || producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire),
                                |chunk| {
                                    let warning = if !precise_word_timing { None }
                                        else if aligner.is_some() { Some(SKY_SENTENCE_WARNING) }
                                        else { Some(crate::playback_status::WORD_TIMING_UNAVAILABLE) };
                                    queue_sentence!((Vec::<TimedWord>::new(), chapter, sentence_index, warning), chunk.to_vec())
                                }) {
                                Ok(accepted) => accepted,
                                Err(error) => { stream_error = Some(error); false }
                            }
                        });
                    #[cfg(feature = "benchmark-sentence-trace")]
                    if let Some(id) = producer_trace_run_id.as_deref() {
                        crate::benchmark::trace_sentence(id, "sky_synthesis_end", _trace_index,
                            serde_json::json!({"frames": stream_frames, "completed": matches!(&result, Ok(true))}));
                    }
                    if let Some(error) = stream_error {
                        if sentence_failed!(error.to_string()) { continue; }
                        break;
                    }
                    match result {
                        Err(error) => {
                            if sentence_failed!(format!("Sky synthesis failed: {error}")) { continue; }
                            break;
                        }
                        Ok(false) => break,
                        Ok(true) => {}
                    }
                    if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                    let pcm = match stream.finish() {
                        Some(pcm) => pcm,
                        None => {
                            if let Ok(mut state) = queue_timeline.lock() {
                                state.queue.mark_prepared((chapter, sentence_index), false, false);
                            }
                            continue;
                        }
                    };
                    if let Err(error) = sentence_failure::check_audio(&pcm) {
                        if sentence_failed!(error.to_string()) { continue; }
                        break;
                    }
                    let mut timings = Vec::new();
                    let mut warning = None;
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let mut unsupported_transcript = false;
                    if precise_word_timing && aligner.is_some() {
                        if let Ok(mut state) = queue_timeline.lock() { state.queue.word_timing((chapter, sentence_index)); }
                        #[cfg(feature = "benchmark-sentence-trace")]
                        if let Some(id) = producer_trace_run_id.as_deref() {
                            crate::benchmark::trace_sentence(id, "sky_transcript_start", _trace_index, serde_json::json!({}));
                        }
                        let candidates = reader_tts::sky_transcript::candidate_words(sentence, |text| frontend.phonemize_sky(text));
                        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        { unsupported_transcript = candidates.as_ref().err().is_some_and(|error|
                            error.is::<reader_tts::sky_transcript::UnsupportedTranscript>());
                        }
                        #[cfg(feature = "benchmark-sentence-trace")]
                        if let Some(id) = producer_trace_run_id.as_deref() {
                            crate::benchmark::trace_sentence(id, "sky_transcript_end", _trace_index,
                                serde_json::json!({"supported": candidates.is_ok()}));
                            crate::benchmark::trace_sentence(id, "sky_alignment_start", _trace_index, serde_json::json!({}));
                        }
                        let aligned = candidates.ok().and_then(|words| {
                            if rate != 24_000 || pcm.len() > 24_000 * 20 { return None; }
                            let words = words.into_iter().map(|word| reader_align::SpokenWord { spoken: word.spoken, source: word.source }).collect::<Vec<_>>();
                            aligner.as_deref_mut()?.align_24khz(&pcm, &words).ok()
                                .and_then(|words| reader_align::merge_display_intervals(&words).ok())
                        });
                        #[cfg(feature = "benchmark-sentence-trace")]
                        if let Some(id) = producer_trace_run_id.as_deref() {
                            crate::benchmark::trace_sentence(id, "sky_alignment_end", _trace_index,
                                serde_json::json!({"aligned": aligned.is_some()}));
                        }
                        if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                        if let Some(words) = aligned {
                            let mapped = words.into_iter().map(|word| Some(TimedWord { chapter,
                                start: (word.start_seconds * rate as f64).round() as u64,
                                end: (word.end_seconds * rate as f64).round() as u64,
                                source: source_offset.checked_add(word.source.start)?..source_offset.checked_add(word.source.end)?,
                                timing_source: crate::highlight_transition::TimingSource::Alignment,
                            })).collect::<Option<Vec<_>>>();
                            if let Some(mapped) = mapped.filter(|mapped| crate::cache_timings::valid(sentence, source_offset, pcm.len(),
                                mapped.iter().map(|word| (word.source.clone(), word.start, word.end)))) { timings = mapped; }
                        }
                        if timings.is_empty() { warning = Some(SKY_SENTENCE_WARNING); }
                    } else if precise_word_timing {
                        warning = Some(crate::playback_status::WORD_TIMING_UNAVAILABLE);
                    }
                    #[cfg(feature = "benchmark-sentence-cache")]
                    log::info!("sky_word_timing chapter={chapter} sentence={sentence_index} words={}", timings.len());
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    if let (Some(generation), Some(key)) = (cache_generation, cache_key.filter(|_| warning.is_none()
                        || (warning == Some(crate::playback_status::WORD_TIMING_UNAVAILABLE)
                            && crate::sky_cache_policy::cache_missing_timing(precise_word_timing,
                                alignment_files_missing, aligner.is_some(), timings.len()))
                        || (warning == Some(SKY_SENTENCE_WARNING) && crate::sky_cache_policy::cache_unsupported_transcript(
                            precise_word_timing, aligner.is_some(), unsupported_transcript, timings.len())))) {
                        if producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire) {
                            let cached_warning = unsupported_transcript.then_some(SKY_SENTENCE_WARNING);
                            let result = cache_sentence(generation, key, rate, &pcm, &timings, sentence, source_offset, &producer_alive, None, cached_warning, cache_disk.as_ref());
                            #[cfg(feature = "diagnostic-sky-cache")]
                            log::info!("sentence_cache_store model=sky chapter={chapter} sentence={sentence_index} words={} outcome={result:?}", timings.len());
                            #[cfg(not(feature = "diagnostic-sky-cache"))]
                            let _ = result;
                        }
                    }
                    if !queue_sentence!((timings, chapter, sentence_index, warning), pcm; true) { break; }
                    continue;
                }
                if let Some(LeokaniEngine { tts, frontend, contextual }) = leokani.as_deref_mut() {
                    #[cfg(feature = "benchmark-leokani-primed")]
                    {
                        let can_consider_pair = priming.may_group(chapter, was_deferred);
                        let first_data = &producer_book.chapters[chapter].sentences[sentence_index];
                        let first = leokani_primed::SentenceInfo {
                            text: sentence, chapter, sentence: sentence_index, source_offset,
                            paragraph: first_data.block_type.as_deref() == Some("paragraph"),
                            block_start: first_data.is_block_start, block_end: first_data.is_block_end,
                            image_before: false, verified_space_before: false,
                        };
                        let pair_ok = can_consider_pair && sentences.peek().is_some_and(|(_, next)| {
                            let data = &producer_book.chapters[next.chapter].sentences[next.sentence];
                            let next_info = leokani_primed::SentenceInfo {
                                text: next.text, chapter: next.chapter, sentence: next.sentence,
                                source_offset: next.source_offset,
                                paragraph: data.block_type.as_deref() == Some("paragraph"),
                                block_start: data.is_block_start, block_end: data.is_block_end,
                                image_before: producer_book.chapters[next.chapter].images.iter().any(|image| image.sentence_index == next.sentence),
                                verified_space_before: chapter == next.chapter && leokani_primed::verified_body_space(
                                    &producer_book.chapters[chapter].plain_text, producer_book.chapters[chapter].title.len(),
                                    leokani_primed::BodySpan { text: sentence, start: first_data.start_index, end: first_data.end_index },
                                    leokani_primed::BodySpan { text: next.text, start: data.start_index, end: data.end_index }),
                            };
                            leokani_primed::eligible(first, next_info)
                                && first.text.len().checked_add(next_info.text.len()).is_some_and(|len| len <= 8192)
                        });
                        if pair_ok {
                            let (next_index, next) = sentences.next().expect("peeked sentence");
                            let mut observed_this_attempt = false;
                            let data = &producer_book.chapters[next.chapter].sentences[next.sentence];
                            let second = leokani_primed::SentenceInfo {
                                text: next.text, chapter: next.chapter, sentence: next.sentence,
                                source_offset: next.source_offset,
                                paragraph: data.block_type.as_deref() == Some("paragraph"),
                                block_start: data.is_block_start, block_end: data.is_block_end,
                                image_before: producer_book.chapters[next.chapter].images.iter().any(|image| image.sentence_index == next.sentence),
                                verified_space_before: chapter == next.chapter && leokani_primed::verified_body_space(
                                    &producer_book.chapters[chapter].plain_text, producer_book.chapters[chapter].title.len(),
                                    leokani_primed::BodySpan { text: sentence, start: first_data.start_index, end: first_data.end_index },
                                    leokani_primed::BodySpan { text: next.text, start: data.start_index, end: data.end_index }),
                            };
                            // Generate and validate the whole candidate before queueing either
                            // part; on any failure retry both original sentences independently.
                            let attempt = (|| -> Result<_, Box<dyn std::error::Error>> {
                                let g = contextual.as_mut().ok_or("contextual frontend unavailable")?;
                                let inputs = [reader_tts::chunking::Sentence { text: first.text, source_start: first.source_offset },
                                    reader_tts::chunking::Sentence { text: second.text, source_start: second.source_offset }];
                                let mut chunks = reader_tts::chunking::plan(&inputs,
                                    reader_tts::chunking::Limits { max_sentences: 2, max_tokens: 400 },
                                    |text| { let piece = g.phrase_words(text)?; Ok(reader_tts::chunking::Measurement {
                                        phonemes: piece.phonemes,
                                        words: Some(piece.words.into_iter().map(|word| reader_tts::leokani::WordMapping {
                                            source_bytes: word.source, phoneme_bytes: word.phonemes,
                                        }).collect()),
                                    }) }, |phonemes| tts.token_count(phonemes))?;
                                if chunks.len() != 1 { return Err("pair exceeds model token limit".into()); }
                                let chunk = chunks.pop().unwrap();
                                if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) {
                                    return Err("playback cancelled".into());
                                }
                                if !observed_group {
                                    observed_group = true;
                                    observed_this_attempt = true;
                                    emit_playback_event!("experimental_leokani_primed_start", serde_json::json!({
                                        "text": chunk.text, "chapter": chapter, "first_sentence": sentence_index,
                                        "second_sentence": next.sentence,
                                    }));
                                }
                                let audio = tts.synthesize_phonemes(&chunk.phonemes, generation_speed)?;
                                let segments = leokani_primed::split_pair(first, second, &chunk, &audio)?;
                                Ok((chunk, audio, segments))
                            })();
                            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                            match attempt {
                                Ok((chunk, audio, segments)) => {
                                    if observed_this_attempt {
                                        emit_playback_event!("experimental_leokani_primed_group", serde_json::json!({
                                            "text": chunk.text, "chapter": chapter, "first_sentence": sentence_index,
                                            "second_sentence": next.sentence, "samples": audio.pcm.len(),
                                            "transition_sample": segments[1].samples.start,
                                        }));
                                    }
                                    let mut queued = true;
                                    for segment in segments {
                                        let timings = segment.words.into_iter().map(|word| TimedWord {
                                            chapter: segment.chapter, start: word.samples.start as u64,
                                            end: word.samples.end as u64, source: word.source_bytes, timing_source: crate::highlight_transition::TimingSource::Model,
                                        }).collect();
                                        if !queue_sentence!((timings, segment.chapter, segment.sentence, None), audio.pcm[segment.samples].to_vec()) {
                                            queued = false; break;
                                        }
                                    }
                                    if !queued { break; }
                                    continue;
                                }
                                Err(_) => {
                                    if observed_this_attempt {
                                        emit_playback_event!("experimental_leokani_primed_fallback", serde_json::json!({
                                            "chapter": chapter, "first_sentence": sentence_index, "second_sentence": next.sentence,
                                        }));
                                    }
                                    // The next item is consumed only after a successful group;
                                    // on fallback retain it for an independent request.
                                    deferred = Some((next_index, next));
                                }
                            }
                        }
                    }
                    #[cfg(feature = "benchmark")]
                    emit_playback_event!("synthesis_start", serde_json::json!({"text": sentence}));
                    #[cfg(feature = "diagnostic-leokani-inference-threads")]
                    let phonemization_started = std::time::Instant::now();
                    let phonemized = reader_tts::espeak::phonemize_prefer_context(contextual.as_mut(), frontend, &sentence);
                    #[cfg(feature = "diagnostic-leokani-inference-threads")]
                    log::info!("leokani_thread_study phonemized job={job_id} chapter={chapter} sentence={sentence_index} tokens={:?} elapsed_us={}",
                        phonemized.as_ref().ok().map(|p| tts.token_count(&p.phonemes)), phonemization_started.elapsed().as_micros());
                    // The native tokenizer omits unsupported phoneme graphemes.
                    // Keep its existing audio behavior, but warn for this
                    // presented sentence rather than silently implying fidelity.
                    let unsupported_phonemes = phonemized.as_ref().is_ok_and(|p| tts.has_unsupported_phonemes(&p.phonemes));
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let cache_key = phonemized.as_ref().ok().and_then(|p| {
                        (!unsupported_phonemes && !(cfg!(feature = "diagnostic-long-force-stream") && tts.token_count(&p.phonemes) > 400))
                            .then(|| SentenceCacheKey {
                                book: Arc::downgrade(&producer_book), voice: cache_voice_key.clone(), chapter,
                                sentence: sentence_index, input: SentenceCacheInput::Leokani {
                                    phonemes: p.phonemes.clone(), provenance: p.provenance.clone(),
                                    provenance_complete: p.provenance_complete, speed_percent: generation_speed_percent,
                                },
                            })
                    });
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let mut cache_generation = None;
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    if let Some(key) = cache_key.as_ref() {
                        let cached = SENTENCE_CACHE.lock().ok().map(|mut cache| {
                            cache.retain(|key| key.book.strong_count() > 0);
                            let found = cache.get(key).filter(|entry| model_rate::cache_compatible(entry.sample_rate, rate)).cloned();
                            (found, cache.generation())
                        });
                        if let Some((cached, generation)) = cached {
                            cache_generation = Some(generation);
                            let cached = cached.and_then(|entry| entry.materialize(key, &producer_alive, &producer_allowed))
                                .or_else(|| cache_disk.as_ref()?.load(key, rate, sentence, source_offset, &producer_alive, &producer_allowed));
                            #[cfg(feature = "benchmark-sentence-cache")]
                            if _trace_index < 64 { if let Some(id) = benchmark_run {
                                crate::benchmark::emit_repeated_for(id, "sentence_cache_lookup", serde_json::json!({
                                    "job":job_id, "model":"leokani", "chapter":chapter, "sentence":sentence_index,
                                    "hit":cached.is_some(), "frames":cached.as_ref().map(|entry| entry.pcm.len()),
                                    "words":cached.as_ref().map(|entry| entry.words.len())
                                }));
                            }}
                            if let Some(cached) = cached {
                            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                            #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                            log::info!("preload_contention leokani_cache_hit chapter={chapter} sentence={sentence_index} words={}", cached.words.len());
                            #[cfg(feature = "diagnostic-cached-output-digest")]
                            log_cached_output(chapter, sentence_index, &cached);
                            if !queue_sentence!((cached.words, chapter, sentence_index, cached.warning), cached.pcm; true) { break; }
                            continue;
                            }
                            #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                            log::info!("preload_contention leokani_cache_miss chapter={chapter} sentence={sentence_index}");
                        }
                    }
                    let run = match PlaybackInference::register(job_id) {
                        Ok(Some(run)) => run,
                        Ok(None) => break,
                        Err(error) => { let _ = queue_error!(error); break; }
                    };
                    if phonemized.as_ref().is_ok_and(|p| tts.token_count(&p.phonemes) > 400) {
                        let p = phonemized.expect("checked phonemization");
                        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        if let Ok(mut state) = queue_timeline.lock() {
                            state.playback_durations.record_streamed_minimum((chapter, sentence_index), 0, rate);
                        }
                        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        let mut queued_frames = 0u64;
                        let mut stream_has_audio = false;
                        let mut stream_all_timed = true;
                        let mut last_timed_source_end = source_offset;
                        #[cfg(feature = "diagnostic-cached-output-digest")]
                        use sha2::{Digest, Sha256};
                        #[cfg(feature = "diagnostic-cached-output-digest")]
                        let (mut stream_pcm_digest, mut stream_timing_digest, mut stream_word_count) = (Sha256::new(), Sha256::new(), 0usize);
                        #[cfg(feature = "benchmark")]
                        let mut chunks = 0usize;
                        #[cfg(feature = "diagnostic-leokani-inference-threads")]
                        let mut chunk_started = std::time::Instant::now();
                        #[cfg(feature = "diagnostic-preload-timing")]
                        log::info!("preload_contention playback_long_synthesis_begin job={job_id} chapter={chapter} sentence={sentence_index}");
                        let result = tts.stream_phonemes_chunked_audio_fallback_with_options(
                            sentence, &p.phonemes, generation_speed, p.provenance.as_deref(), Some(&run.options), |chunk, mapped_provenance| {
                            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { return Ok(false); }
                            #[cfg(feature = "diagnostic-leokani-inference-threads")]
                            log::info!("leokani_thread_study chunk job={job_id} chapter={chapter} sentence={sentence_index} start={} frames={} render_us={}",
                                chunk.start_sample, chunk.audio.pcm.len(), chunk_started.elapsed().as_micros());
                            let mapped = leokani_chunk_mapping::best_effort(
                                sentence, &p.phonemes, chunk.phoneme_bytes.clone(),
                                &chunk.audio, p.provenance.as_deref(), mapped_provenance,
                            );
                            let incomplete = !p.provenance_complete || mapped.as_ref().is_none_or(|mapped| mapped.omitted_source_ranges > 0);
                            let mut timings: Vec<TimedWord> = mapped.map(|mapped| mapped.words).unwrap_or_default().into_iter().map(|w| TimedWord {
                                chapter, start: w.samples.start as u64, end: w.samples.end as u64,
                                source: source_offset + w.source_bytes.start..source_offset + w.source_bytes.end,
                                timing_source: crate::highlight_transition::TimingSource::Model,
                            }).collect();
                            let valid = crate::cache_timings::valid_after(sentence, source_offset, chunk.audio.pcm.len(),
                                last_timed_source_end, timings.iter().map(|word| (word.source.clone(), word.start, word.end)));
                            if valid {
                                last_timed_source_end = timings.last().map_or(last_timed_source_end, |word| word.source.end);
                            } else {
                                timings.clear();
                            }
                            #[cfg(feature = "diagnostic-cached-output-digest")]
                            {
                                for sample in &chunk.audio.pcm { stream_pcm_digest.update(sample.to_le_bytes()); }
                                for word in &timings {
                                    for value in [word.chapter as u64, word.start + chunk.start_sample as u64,
                                        word.end + chunk.start_sample as u64, word.source.start as u64, word.source.end as u64] {
                                        stream_timing_digest.update(value.to_le_bytes());
                                    }
                                    stream_timing_digest.update([0]);
                                    stream_word_count += 1;
                                }
                            }
                            let warning = leokani_warning::message(unsupported_phonemes, incomplete || !valid);
                            if !chunk.audio.pcm.is_empty() {
                                stream_has_audio = true;
                                stream_all_timed &= warning.is_none() && !timings.is_empty();
                            }
                            #[cfg(feature = "benchmark")]
                            if chunks == 0 && !chunk.audio.pcm.is_empty() {
                                emit_playback_event!("first_pcm", serde_json::json!({"model":"leokani", "samples":chunk.audio.pcm.len(), "sample_rate":rate}));
                            }
                            #[cfg(feature = "benchmark")]
                            { chunks += 1; }
                            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            if let Ok(mut state) = queue_timeline.lock() {
                                let rendered = chunk.start_sample as u64 + chunk.audio.pcm.len() as u64;
                                state.playback_durations.record_streamed_minimum((chapter, sentence_index), rendered, rate);
                            }
                            let terminal = chunk.phoneme_bytes.end == p.phonemes.len();
                            let (queued, _chunk_frames) = queue_sentence!((timings, chapter, sentence_index, warning),
                                chunk.audio.pcm; false, terminal);
                            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            { queued_frames += _chunk_frames; }
                            #[cfg(feature = "diagnostic-leokani-inference-threads")]
                            { chunk_started = std::time::Instant::now(); }
                            Ok(queued)
                        });
                        drop(run);
                        match result {
                            Ok(progress) if progress.completed && !stream_has_audio => {
                                if !sentence_failed!("Speech synthesis produced no audio".to_string()) { break; }
                            }
                            Ok(progress) if progress.completed => {
                                #[cfg(feature = "diagnostic-cached-output-digest")]
                                log::info!("preload_contention streamed_output_digest chapter={chapter} sentence={sentence_index} frames={} words={} pcm={:x} timing={:x}",
                                    progress.samples, stream_word_count, stream_pcm_digest.finalize(), stream_timing_digest.finalize());
                                if producer_alive.load(Ordering::Acquire)
                                    && producer_allowed.load(Ordering::Acquire) {
                                    if let Ok(mut state) = queue_timeline.lock() {
                                        // The handoff already applied the terminal quiet-tail
                                        // trim. Its accepted PCM gives the full duration even
                                        // while output is paused on an earlier sentence.
                                        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                                        {
                                            state.playback_durations.record((chapter, sentence_index), queued_frames, rate);
                                            #[cfg(feature = "diagnostic-preload-timing")]
                                            log::info!("preload_contention streamed_duration chapter={chapter} sentence={sentence_index} frames={queued_frames} rate={rate}");
                                        }
                                        state.queue.mark_prepared((chapter, sentence_index), stream_all_timed, false);
                                    }
                                }
                                #[cfg(feature = "benchmark")]
                                emit_playback_event!("synthesis_complete", serde_json::json!({"model":"leokani", "samples":progress.samples, "sample_rate":rate, "chunks":chunks, "long_phrase_chunked":true}));
                            },
                            Ok(_) => break,
                            Err(error) => if !sentence_failed!(error.to_string()) { break; }
                        }
                        continue;
                    }
                    #[cfg(feature = "diagnostic-leokani-inference-threads")]
                    let synthesis_started = std::time::Instant::now();
                    let result = phonemized.and_then(|p| tts.synthesize_sentence_with_options(sentence, &p, generation_speed, Some(&run.options)))
                        .and_then(|speech| { sentence_failure::check_audio(&speech.pcm)?; Ok(speech) });
                    drop(run);
                    if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                    #[cfg(feature = "diagnostic-leokani-inference-threads")]
                    log::info!("leokani_thread_study synthesized job={job_id} chapter={chapter} sentence={sentence_index} elapsed_us={}",
                        synthesis_started.elapsed().as_micros());
                    match result {
                        Ok(reader_tts::leokani::MappedSentence { pcm, words: timings, incomplete }) => {
                            #[cfg(feature = "benchmark")]
                            if !pcm.is_empty() { emit_playback_event!("first_pcm", serde_json::json!({"model":"leokani", "samples":pcm.len(), "sample_rate":rate})); }
                            #[cfg(feature = "benchmark")]
                            if !pcm.is_empty() { emit_playback_event!("synthesis_complete", serde_json::json!({"model":"leokani", "samples":pcm.len(), "sample_rate":rate})); }
                            let mut mapped: Vec<TimedWord> = timings.unwrap_or_default().into_iter().map(|w| TimedWord { chapter, start: w.samples.start as u64, end: w.samples.end as u64, source: source_offset + w.source_bytes.start..source_offset + w.source_bytes.end, timing_source: crate::highlight_transition::TimingSource::Model }).collect();
                            let valid = crate::cache_timings::valid(sentence, source_offset, pcm.len(),
                                mapped.iter().map(|word| (word.source.clone(), word.start, word.end)));
                            if !valid { mapped.clear(); }
                            let warning = leokani_warning::message(unsupported_phonemes, incomplete || !valid);
                            #[cfg(feature = "diagnostic-leokani-inference-threads")]
                            let cache_started = std::time::Instant::now();
                            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            if let (Some(generation), Some(key)) = (cache_generation, cache_key) {
                                if producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire) {
                                    cache_sentence(generation, key, rate, &pcm, &mapped, sentence, source_offset, &producer_alive, None, warning, cache_disk.as_ref());
                                }
                            }
                            #[cfg(feature = "diagnostic-leokani-inference-threads")]
                            log::info!("leokani_thread_study foreground_cached job={job_id} chapter={chapter} sentence={sentence_index} elapsed_us={}",
                                cache_started.elapsed().as_micros());
                            if !queue_sentence!((mapped, chapter, sentence_index, warning), pcm; true) { break; }
                        },
                        Err(e) => if !sentence_failed!(e.to_string()) { break; }
                    }
                    continue;
                }
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                let cache_alignment = crate::sentence_cache::active_alignment_key(precise_word_timing,
                    alignment_files_missing, phonon_alignment_cache_key.as_ref().filter(|_| aligner.is_some()))
                    .map(|key| key.cloned());
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                let phonon_cache_key = cache_alignment.map(|alignment| SentenceCacheKey {
                    book: Arc::downgrade(&producer_book), voice: cache_voice_key.clone(), chapter,
                    sentence: sentence_index,
                    input: if voice.is_waveform() {
                        SentenceCacheInput::Waveform { speed_percent: generation_speed_percent, aligner: alignment }
                    } else { SentenceCacheInput::Phonon { aligner: alignment } },
                });
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                let mut phonon_cache_generation = None;
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                if let Some(key) = phonon_cache_key.as_ref() {
                    let cached = SENTENCE_CACHE.lock().ok().map(|mut cache| {
                        cache.retain(|key| key.book.strong_count() > 0);
                        let found = cache.get(key).filter(|entry| model_rate::cache_compatible(entry.sample_rate, rate)).cloned();
                        (found, cache.generation())
                    });
                    if let Some((cached, generation)) = cached {
                        phonon_cache_generation = Some(generation);
                        let cached = cached.and_then(|entry| entry.materialize(key, &producer_alive, &producer_allowed))
                            .or_else(|| cache_disk.as_ref()?.load(key, rate, sentence, source_offset, &producer_alive, &producer_allowed));
                        #[cfg(feature = "benchmark-sentence-cache")]
                        if _trace_index < 64 { if let Some(id) = benchmark_run {
                            crate::benchmark::emit_repeated_for(id, "sentence_cache_lookup", serde_json::json!({
                                "job":job_id, "model":bench_model, "chapter":chapter, "sentence":sentence_index,
                                "hit":cached.is_some(), "frames":cached.as_ref().map(|entry| entry.pcm.len()),
                                "words":cached.as_ref().map(|entry| entry.words.len())
                            }));
                        }}
                        if let Some(cached) = cached {
                        if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                        let warning = (precise_word_timing && aligner.is_none())
                            .then_some(crate::playback_status::WORD_TIMING_UNAVAILABLE);
                        if !queue_sentence!((cached.words, chapter, sentence_index, warning), cached.pcm; true) { break; }
                        continue;
                        }
                    }
                }
                #[cfg(all(feature = "benchmark-phonon-pipeline", not(feature = "benchmark-pipeline-first-write")))]
                if sentence.len() > 64 * 1024 {
                    let _ = align_worker::send(&pipeline_requests, Err("Experimental pipeline source exceeds 64 KiB".into()), &producer_alive, &producer_allowed);
                    break;
                }
                // This experiment changes synthesis text only for an entire
                // identified chapter heading. Its transcript was normalized
                // from exactly that rewritten text and maps back to `sentence`.
                #[cfg(feature = "experimental-phonon-chapter-headings")]
                let chapter_rewrite = {
                    let chapter_data = &producer_book.chapters[chapter];
                    let metadata = &chapter_data.sentences[sentence_index];
                    (voice == Voice::Phonon && reader_tts::chapter_heading::is_heading_context(
                        sentence, sentence_index, &chapter_data.title, metadata.block_type.as_deref(),
                        metadata.is_block_start, metadata.is_block_end,
                    )).then(|| reader_tts::chapter_heading::rewrite_chapter_heading(sentence).ok()).flatten()
                };
                #[cfg(feature = "experimental-phonon-chapter-headings")]
                let synthesis_text = chapter_rewrite.as_ref().map_or(sentence, |(text, _)| text.as_str());
                #[cfg(not(feature = "experimental-phonon-chapter-headings"))]
                let synthesis_text = sentence;
                #[cfg(feature = "benchmark")]
                emit_playback_event!("synthesis_start", serde_json::json!({"text": synthesis_text, "source_text": sentence}));
                #[cfg(not(feature = "benchmark-phonon-long-stream"))]
                let mut pcm = Vec::new();
                #[cfg(feature = "benchmark-phonon-long-stream")]
                let pcm: Vec<f32>;
                #[cfg(feature = "benchmark-phonon-long-stream")]
                let mut long_stream = phonon_long_stream::LongStream::new(phonon_long_stream::ALIGN_LIMIT_FRAMES);
                #[cfg(feature = "benchmark-phonon-long-stream")]
                let mut long_error = None;
                #[cfg(feature = "benchmark-phonon-long-stream")]
                let mut long_rejected = false;
                #[cfg(feature = "benchmark-phonon-long-stream")]
                let mut long_frames = 0usize;
                #[cfg(feature = "benchmark-phonon-long-stream")]
                let mut long_digest = { use sha2::Digest; sha2::Sha256::new() };
                // The benchmark-only candidate must bound the full-sentence
                // PCM handed across threads. It deliberately rejects longer
                // audio instead of silently truncating it.
                #[cfg(any(feature = "benchmark-cold-align-overlap", all(feature = "benchmark-phonon-pipeline", not(feature = "benchmark-pipeline-first-write"))))]
                let mut too_long = false;
                let mut receive_pcm = |chunk: &[f32]| {
                    if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) {
                        #[cfg(feature = "benchmark-phonon-long-stream")]
                        { long_rejected = true; }
                        return false;
                    }
                    #[cfg(any(feature = "benchmark-cold-align-overlap", all(feature = "benchmark-phonon-pipeline", not(feature = "benchmark-pipeline-first-write"))))]
                    if pcm.len().checked_add(chunk.len()).is_none_or(|len| len > 24_000 * 20) {
                        too_long = true;
                        return false;
                    }
                    #[cfg(feature = "benchmark")]
                    if !chunk.is_empty() { emit_playback_event!("first_pcm", serde_json::json!({"model":bench_model, "samples":chunk.len(), "sample_rate":rate})); }
                    #[cfg(all(feature = "benchmark-phonon-pipeline", not(feature = "benchmark-pipeline-first-write")))]
                    {
                        if pcm.try_reserve_exact(chunk.len()).is_err() || pcm.capacity() > 24_000 * 20 {
                            too_long = true;
                            return false;
                        }
                    }
                    #[cfg(feature = "benchmark-phonon-long-stream")]
                    {
                        long_frames = long_frames.saturating_add(chunk.len());
                        { use sha2::Digest; for sample in chunk { long_digest.update(sample.to_le_bytes()); } }
                        match long_stream.push_cancellable(chunk, || {
                            producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire)
                        }, |samples| {
                            queue_sentence!((Vec::<TimedWord>::new(), chapter, sentence_index, Some(PHONON_ALIGNMENT_WARNING)), samples)
                        }) {
                            Ok(true) => true,
                            Ok(false) => { long_rejected = true; false },
                            Err(error) => { long_error = Some(error); false },
                        }
                    }
                    #[cfg(not(feature = "benchmark-phonon-long-stream"))]
                    { pcm.extend_from_slice(chunk); true }
                };
                let mut own_words = None;
                let synthesis = if let Some(engine) = waveform.as_deref_mut() {
                    engine.synthesize(synthesis_text, generation_speed).map(|speech| {
                        receive_pcm(&speech.pcm);
                        own_words = voice.model_word_timing().then_some(speech.words);
                    })
                } else {
                    engine.unwrap().stream(synthesis_text, receive_pcm).map_err(|error| error.to_string())
                };
                if let Err(e) = synthesis {
                    #[cfg(any(feature = "benchmark-cold-align-overlap", all(feature = "benchmark-phonon-pipeline", not(feature = "benchmark-pipeline-first-write"))))]
                    let message = if too_long { "Experimental alignment input exceeds 20 seconds".to_string() } else { e.to_string() };
                    #[cfg(not(any(feature = "benchmark-cold-align-overlap", all(feature = "benchmark-phonon-pipeline", not(feature = "benchmark-pipeline-first-write")))))]
                    let message = e.to_string();
                    #[cfg(feature = "benchmark-phonon-pipeline")]
                    { let _ = align_worker::send(&pipeline_requests, Err(message), &producer_alive, &producer_allowed); break; }
                    #[cfg(not(feature = "benchmark-phonon-pipeline"))]
                    {
                        if sentence_failed!(message) { continue; }
                        break;
                    }
                }
                #[cfg(feature = "benchmark-phonon-long-stream")]
                {
                    if let Some(error) = long_error { let _ = queue_error!(error.to_string()); break; }
                    if long_rejected || !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                    match long_stream.finish() {
                        Some(short) => pcm = short,
                        None => {
                            let digest = { use sha2::Digest; format!("{:x}", long_digest.finalize()) };
                            first_phonon_digest = false;
                            emit_playback_event!("synthesis_complete", serde_json::json!({"model":bench_model, "samples":long_frames, "sample_rate":rate, "pcm_f32le_sha256":digest, "long_streamed":true, "highlighted":false}));
                            emit_playback_event!("alignment_complete", serde_json::json!({"model":bench_model, "available":false, "outcome":"long_stream_unaligned", "pcm_frames":long_frames, "word_count":0, "valid_ranges":false, "words":[]}));
                            continue;
                        }
                    }
                }
                #[cfg(any(feature = "benchmark-cold-align-overlap", all(feature = "benchmark-phonon-pipeline", not(feature = "benchmark-pipeline-first-write"))))]
                if too_long {
                    #[cfg(feature = "benchmark-phonon-pipeline")]
                    { let _ = align_worker::send(&pipeline_requests, Err("Experimental alignment input exceeds 20 seconds".into()), &producer_alive, &producer_allowed); break; }
                    #[cfg(not(feature = "benchmark-phonon-pipeline"))]
                    { let _ = queue_error!("Experimental alignment input exceeds 20 seconds".into()); break; }
                }
                #[cfg(feature = "benchmark")]
                if !pcm.is_empty() {
                    let digest = if first_phonon_digest || cfg!(feature = "benchmark-sentence-trace") {
                        use sha2::{Digest, Sha256};
                        let mut hash = Sha256::new();
                        for sample in &pcm { hash.update(sample.to_le_bytes()); }
                        first_phonon_digest = false;
                        Some(format!("{:x}", hash.finalize()))
                    } else { None };
                    emit_playback_event!("synthesis_complete", serde_json::json!({"model":bench_model, "samples":pcm.len(), "sample_rate":rate, "pcm_f32le_sha256":digest}));
                }
                if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                #[cfg(not(feature = "benchmark-phonon-pipeline"))]
                if let Err(error) = sentence_failure::check_audio(&pcm) {
                    if sentence_failed!(error.to_string()) { continue; }
                    break;
                }
                let paradee_nonverbal = voice.is_waveform() && reader_tts::paradee::is_nonverbal(sentence);
                #[cfg(not(any(feature = "benchmark-phonon-pipeline", feature = "benchmark-phonon-deferred-windowed")))]
                if precise_word_timing && !paradee_nonverbal {
                    if let Ok(mut state) = queue_timeline.lock() { state.queue.word_timing((chapter, sentence_index)); }
                }
                #[cfg(feature = "experimental-phonon-chapter-headings")]
                let words = chapter_rewrite.map_or_else(|| alignment_transcript(voice.is_waveform(), sentence).unwrap_or_default(),
                    |(_, words)| words.into_iter().map(|word| reader_align::SpokenWord { spoken: word.spoken, source: word.source }).collect());
                #[cfg(not(feature = "experimental-phonon-chapter-headings"))]
                let words = if own_words.is_some() { Vec::new() } else {
                    alignment_transcript(voice.is_waveform(), sentence).unwrap_or_default()
                };
                #[cfg(feature = "benchmark-phonon-deferred-windowed")]
                {
                    let key = deferred_align_gate::Key { chapter, sentence: sentence_index };
                    let word_bytes = words.iter().fold(words.capacity().checked_mul(std::mem::size_of::<reader_align::SpokenWord>()),
                        |total, word| total.and_then(|n| n.checked_add(word.spoken.capacity())));
                    let eligible = !words.is_empty() && pcm.len() <= 24_000 * 60
                        && sentence.len() <= 512 * 1024 && word_bytes.is_some_and(|bytes| bytes <= 512 * 1024);
                    let slot = eligible.then(|| producer_deferred_gate.reserve(key)).flatten();
                    let (pending, registration) = if let Some(slot) = slot {
                        let job = (slot.clone(), pcm.clone(), words.clone(), chapter, sentence_index, source_offset, sentence.to_owned());
                        if deferred_requests.try_send(job).is_ok() { (true, Some(slot)) }
                        else { producer_deferred_gate.release(&slot); (false, None) }
                    } else { (false, None) };
                    emit_playback_event!("alignment_complete", serde_json::json!({
                        "model":bench_model, "available":false,
                        "outcome":if pending { "deferred_pending" } else { "deferred_unavailable" },
                        "spoken_word_count":words.len(), "pcm_frames":pcm.len(),
                        "word_count":0, "valid_ranges":false, "words":[]
                    }));
                    let warning = if pending { "Word timing is still being calculated." } else { PHONON_ALIGNMENT_WARNING };
                    if !queue_sentence!((Vec::<TimedWord>::new(), chapter, sentence_index, Some(warning)), pcm, registration) { break; }
                    continue;
                }
                #[cfg(all(feature = "benchmark", not(feature = "benchmark-phonon-pipeline")))]
                let spoken_word_count = words.len();
                #[cfg(feature = "benchmark-phonon-pipeline")]
                {
                    #[cfg(not(feature = "benchmark-pipeline-first-write"))]
                    let word_bytes = words.iter().fold(words.capacity().checked_mul(std::mem::size_of::<reader_align::SpokenWord>()), |total, word| total.and_then(|total| total.checked_add(word.spoken.capacity())));
                    #[cfg(not(feature = "benchmark-pipeline-first-write"))]
                    if word_bytes.is_none_or(|bytes| bytes > 512 * 1024) {
                        let _ = align_worker::send(&pipeline_requests, Err("Experimental pipeline metadata exceeds 512 KiB".into()), &producer_alive, &producer_allowed);
                        break;
                    }
                    if !align_worker::send(&pipeline_requests, Ok((pcm, words, chapter, sentence_index, source_offset, sentence.to_owned(), _trace_index)), &producer_alive, &producer_allowed) {
                        if producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire) {
                            let _ = queue_error!("Experimental pipeline disconnected".into());
                        }
                        break;
                    }
                    #[cfg(feature = "benchmark-pipeline-first-write")]
                    if await_first_write {
                        // Avoid competing with first-sentence CTC until the
                        // output worker has actually accepted the first PCM.
                        // Failure, disconnect and cancellation release this
                        // wait through the shared cancellation-aware helper.
                        if !align_worker::wait_first_write(&first_write_rx, &producer_alive, &producer_allowed, &pipeline_worker_done) {
                            if pipeline_worker_done.load(Ordering::Acquire)
                                && producer_alive.load(Ordering::Acquire)
                                && producer_allowed.load(Ordering::Acquire) {
                                let _ = queue_error!("Experimental alignment worker exited before first output".into());
                            }
                            break;
                        }
                        await_first_write = false;
                    }
                    continue;
                }
                #[cfg(not(feature = "benchmark-phonon-pipeline"))]
                {
                #[cfg(all(feature = "benchmark-sentence-trace", not(feature = "benchmark-cold-align-overlap")))]
                if let Some(id) = producer_trace_run_id.as_deref() { crate::benchmark::trace_sentence(id, "alignment_start", _trace_index, serde_json::json!({})); }
                #[cfg(not(any(feature = "benchmark-cold-align-overlap", feature = "benchmark-lazy-align", feature = "benchmark-phonon-deferred-windowed")))]
                let aligned = aligner.as_deref_mut().filter(|_| !paradee_nonverbal).map(|aligner| {
                    if words.is_empty() { return Err("Unsupported spoken text".into()); }
                    #[cfg(feature = "benchmark-phonon-windowed-align")]
                    return phonon_window_policy::execute(pcm.len(), |route| match route {
                        phonon_window_policy::Route::Windowed =>
                            reader_align::windowed_experiment::run(aligner, &pcm, &words, true,
                                || !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire))
                                .and_then(|output| reader_align::merge_display_intervals(&output.words))
                                .map_err(|e| e.to_string()),
                        phonon_window_policy::Route::Normal =>
                            aligner.align_24khz(&pcm, &words).and_then(|aligned| reader_align::merge_display_intervals(&aligned)).map_err(|e| e.to_string()),
                    });
                    #[cfg(not(feature = "benchmark-phonon-windowed-align"))]
                    aligner.align_24khz(&pcm, &words).and_then(|aligned| reader_align::merge_display_intervals(&aligned)).map_err(|e| e.to_string())
                });
                #[cfg(feature = "benchmark-phonon-deferred-windowed")]
                let aligned: Option<Result<Vec<reader_align::DisplayWordAlignment>, String>> = None;
                #[cfg(feature = "benchmark-lazy-align")]
                let lazy_decision = lazy_align::decide(lazy_align_state, !words.is_empty(),
                    producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire));
                #[cfg(feature = "benchmark-lazy-align")]
                if lazy_decision == lazy_align::Decision::Cancel { break; }
                #[cfg(feature = "benchmark-lazy-align")]
                let lazy_deferred = lazy_decision == lazy_align::Decision::DeferredUnsupported;
                #[cfg(feature = "benchmark-lazy-align")]
                let aligned = if words.is_empty() {
                    if lazy_deferred { None } else if lazy_align_state == lazy_align::State::Ready { Some(Err("Unsupported spoken text".into())) } else { None }
                } else {
                    if lazy_decision == lazy_align::Decision::Load {
                        if producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire) {
                            lazy_align_guard = ALIGNER.lock().ok();
                            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                            let dir = std::path::Path::new(&producer_align_path);
                            let files = [dir.join("model_int8.onnx"), dir.join("vocab.json")];
                            let result = match lazy_align_guard.as_mut() {
                                Some(cache) => model_cache::ModelKey::inspect(&files)
                                    .map_err(|e| e.to_string())
                                    .and_then(|key| {
                                        cache.get_or_try_load(key.clone(), || {
                                            if !files.iter().all(|path| path.is_file()) {
                                                return Err("alignment model is missing".into());
                                            }
                                            reader_align::Wav2VecAligner::load(&files[0], &files[1]).map_err(|e| e.to_string())
                                        }).map(|_| key)
                                    }),
                                None => Err("alignment engine unavailable".into()),
                            };
                            if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                            match result {
                                Ok(key) => { lazy_align_key = Some(key); lazy_align_state = lazy_align::State::Ready; },
                                Err(reason) => {
                                    lazy_align_state = lazy_align::State::Failed;
                                    log::warn!("Phonon word alignment unavailable: {reason}");
                                    if let Ok(mut shared) = producer_timeline.lock() {
                                        shared.warning = Some("Word highlighting unavailable. Try reinstalling the Phonon voice to update its alignment model.".into());
                                    }
                                }
                            }
                        }
                    }
                    if !producer_alive.load(Ordering::Acquire) || !producer_allowed.load(Ordering::Acquire) { break; }
                    match (lazy_align_guard.as_mut(), lazy_align_key.as_ref()) {
                        (Some(cache), Some(key)) => cache.get_or_try_load(key.clone(), || Err::<reader_align::Wav2VecAligner, String>("alignment cache unexpectedly invalidated".into())).ok().map(|aligner| aligner.align_24khz(&pcm, &words).and_then(|aligned| reader_align::merge_display_intervals(&aligned)).map_err(|e| e.to_string())),
                        _ => None,
                    }
                };
                #[cfg(feature = "benchmark-cold-align-overlap")]
                let (pcm, aligned) = {
                    if !align_worker::send(&align_requests, (pcm, words), &producer_alive, &producer_allowed) {
                        if producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire) {
                            let _ = queue_error!("Experimental alignment worker disconnected".into());
                        }
                        break;
                    }
                    let Some(result) = align_worker::receive(&align_responses, &producer_alive, &producer_allowed) else {
                        if producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire) {
                            let _ = queue_error!("Experimental alignment worker disconnected".into());
                        }
                        break;
                    };
                    result
                };
                #[cfg(feature = "benchmark")]
                let alignment_available = aligned.is_some();
                #[cfg(feature = "benchmark")]
                let alignment_outcome = match &aligned {
                    #[cfg(feature = "benchmark-lazy-align")]
                    None if lazy_deferred => "deferred_unsupported_transcript",
                    None => "unavailable",
                    Some(Ok(_)) => "ok",
                    Some(Err(_)) if spoken_word_count == 0 => "unsupported_transcript",
                    Some(Err(_)) => "alignment_error",
                };
                let (mut timings, mut warning): (Vec<TimedWord>, Option<&'static str>) = match aligned { Some(result) => match result {
                    Ok(words) => (words.into_iter().map(|word| TimedWord {
                        chapter,
                        start: (word.start_seconds * rate as f64).round() as u64,
                        end: (word.end_seconds * rate as f64).round() as u64,
                        source: source_offset + word.source.start..source_offset + word.source.end,
                            timing_source: crate::highlight_transition::TimingSource::Alignment,
                    }).collect(), {
                        #[cfg(feature = "benchmark-phonon-windowed-align")]
                        { if pcm.len() > phonon_window_policy::NORMAL_LIMIT { Some("Experimental word timing may be inaccurate.") } else { None } }
                        #[cfg(not(feature = "benchmark-phonon-windowed-align"))]
                        { None }
                    }),
                    Err(_) => {
                        log::warn!("Phonon sentence alignment failed");
                        (Vec::new(), Some(PHONON_ALIGNMENT_WARNING))
                    }
                }, None => (Vec::new(), {
                    #[cfg(feature = "benchmark-lazy-align")]
                    { if lazy_deferred { Some(PHONON_ALIGNMENT_WARNING) } else { None } }
                    #[cfg(not(feature = "benchmark-lazy-align"))]
                    { None }
                }) };
                if let Some(words) = own_words { timings = model_words(&words, chapter, source_offset, 0); }
                let valid_ranges = crate::cache_timings::valid(sentence, source_offset, pcm.len(),
                    timings.iter().map(|word| (word.source.clone(), word.start, word.end)));
                #[cfg(feature = "benchmark")]
                {
                    let alignment_available = alignment_available || !timings.is_empty();
                    let alignment_outcome = if voice.model_word_timing() { "model" } else { alignment_outcome };
                    emit_playback_event!("alignment_complete", serde_json::json!({
                        "model":bench_model, "available":alignment_available, "outcome":alignment_outcome,
                        "spoken_word_count":spoken_word_count, "pcm_frames":pcm.len(),
                        "word_count":timings.len(), "valid_ranges":valid_ranges,
                        "words":timings.iter().map(|word| serde_json::json!({
                            "source_start":word.source.start.checked_sub(source_offset),
                            "source_end":word.source.end.checked_sub(source_offset),
                            "sample_start":word.start, "sample_end":word.end
                        })).collect::<Vec<_>>()
                    }));
                }
                if !timings.is_empty() && !valid_ranges {
                    log::warn!("Phonon sentence alignment produced invalid display ranges");
                    timings.clear();
                    warning = Some(PHONON_ALIGNMENT_WARNING);
                }
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                if let (Some(generation), Some(key)) = (phonon_cache_generation, phonon_cache_key.filter(|_| warning.is_none() && !pcm.is_empty())) {
                    if producer_alive.load(Ordering::Acquire) && producer_allowed.load(Ordering::Acquire) {
                        cache_sentence(generation, key, rate, &pcm, &timings, sentence, source_offset, &producer_alive, None, None, cache_disk.as_ref());
                    }
                }
                if !queue_sentence!((timings, chapter, sentence_index, warning), pcm; true) { break; }
                }
            }
            // A failed or cancelled producer must not leave a stale loading
            // indicator while previously queued output drains.
            if let Ok(mut state) = queue_timeline.lock() { state.queue.clear_preparing(); }
        });
        let mut offset = 0u64;
        let mut output_sentence: Option<((usize, usize), u64)> = None;
        // Begin events declare the full sentence before its PCM is written.
        // Keep the actual accepted count separate for failure checkpointing.
        let mut submitted_frames = 0u64;
        let mut started = false;
        #[cfg(feature = "benchmark-phonon-startup-align")]
        let mut first_begin = true;
        #[cfg(feature = "benchmark-pipeline-first-write")]
        let mut first_write_signalled = false;
        #[cfg(feature = "benchmark")]
        let mut output_announced = false;
        #[cfg(feature = "diagnostic-preload-timing")]
        let mut diagnostic_output_announced = false;
        #[cfg(any(feature = "benchmark", feature = "diagnostic-leokani-inference-threads"))]
        let mut underrun_baseline = None;
        #[cfg(feature = "benchmark-leokani-primed-observe")]
        let queued_trace = benchmark_run.map(str::to_owned);
        #[cfg(feature = "benchmark-leokani-primed-observe")]
        let mut queued_count = 0usize;
        #[cfg(feature = "benchmark-output-trace")]
        let output_trace = benchmark_run.map(str::to_owned);
        #[cfg(feature = "benchmark-output-trace")]
        let mut output_segments = 0usize;
        let mut error = None;
        let mut output_failed = false;
        let mut prebuffered = std::collections::VecDeque::new();
        #[cfg(not(feature = "benchmark"))]
        let allow_startup_buffer = timeline.lock().ok().is_some_and(|shared| shared.allow_startup_buffer);
        #[cfg(not(feature = "benchmark"))]
        if allow_startup_buffer && voice == Voice::Leokani && playback_speed() == 200
            && sleep_preset() != SleepPreset::Chapter
        {
            if let Some(first) = pcm_queue::receive(&rx, &alive) {
                let started_wait = std::time::Instant::now();
                let mut next_settings_read = started_wait;
                let playback_frames_per_second = rate as usize * 2;
                let target_frames = playback_frames_per_second * crate::playback_status::STARTUP_BUFFER_SECONDS;
                if let Ok(mut shared) = timeline.lock() { shared.startup_buffer = Some(Default::default()); }
                let (events, frames) = pcm_queue::collect_startup(&rx, &alive, first, target_frames,
                    std::time::Duration::from_secs(12), || {
                        let now = std::time::Instant::now();
                        if now < next_settings_read { return true; }
                        next_settings_read = now + std::time::Duration::from_millis(100);
                        playback_speed() == 200 && sleep_preset() != SleepPreset::Chapter
                    }, |frames| {
                        if let Ok(mut shared) = timeline.lock() {
                            shared.startup_buffer = Some(crate::playback_status::StartupBuffer::from_frames(
                                frames, playback_frames_per_second));
                        }
                    });
                if let Ok(mut shared) = timeline.lock() { shared.startup_buffer = None; }
                log::info!("Leokani startup buffered {frames}/{target_frames} frames in {} ms",
                    started_wait.elapsed().as_millis());
                prebuffered = events;
            }
        }
        #[cfg(any(feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer"))]
        {
            let mut events = std::collections::VecDeque::new();
            if (voice == Voice::Phonon && cfg!(any(feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer")))
                || (voice == Voice::Sky && cfg!(feature = "benchmark-sky-prebuffer")) {
                if let Some(first) = pcm_queue::receive(&rx, &alive) {
                    let started_wait = std::time::Instant::now();
                    let max_wait_ms = if voice == Voice::Sky { 30_000 }
                        else if cfg!(feature = "benchmark-phonon-short-prebuffer") { 1_500 }
                        else if cfg!(feature = "benchmark-phonon-medium-prebuffer") { 2_000 } else { 10_000 };
                    let captured = pcm_queue::collect_prebuffer(&rx, &alive, first,
                        std::time::Duration::from_millis(max_wait_ms), |metadata, frames| {
                            let (timings, _, _, _) = metadata;
                            let mut previous = 0u64;
                            !timings.is_empty() && timings.iter().all(|word| {
                                let valid = word.source.start < word.source.end
                                    && word.start < word.end && word.end <= frames as u64
                                    && previous <= word.start;
                                previous = word.end;
                                valid
                            })
                        });
                    emit_playback_event!("experimental_aligned_prebuffer", serde_json::json!({
                        "reason": format!("{:?}", captured.reason),
                        "buffered_frames": captured.frames,
                        "completed_sentences": captured.complete,
                        "elapsed_ms": started_wait.elapsed().as_millis(),
                        "max_wait_ms": max_wait_ms, "max_chunks": aligned_prebuffer::MAX_CHUNKS,
                    }));
                    events = captured.events;
                }
            }
            prebuffered = events;
        }
        let mut receive_event = || prebuffered.pop_front().or_else(|| pcm_queue::receive(&rx, &alive));
        #[cfg(feature = "experimental-chapter-sleep-gate")]
        let mut boundary_pcm = None;
        #[cfg(feature = "experimental-chapter-sleep-gate")]
        let mut submitted_prefix = 0;
        #[cfg(feature = "experimental-chapter-sleep-gate")]
        let mut remaining_segment_pcm = 0;
        while let Some(result) = {
            #[cfg(feature = "experimental-chapter-sleep-gate")]
            { boundary_pcm.take().map(|pcm| Ok(pcm_queue::Event::Pcm(pcm))).or_else(&mut receive_event) }
            #[cfg(not(feature = "experimental-chapter-sleep-gate"))]
            { receive_event() }
        } {
            if !alive.load(Ordering::Acquire) {
                break;
            }
            let event = match result {
                Ok(data) => data,
                Err(e) => {
                    error = Some(e);
                    break;
                }
            };
            match event {
                pcm_queue::Event::Begin { metadata, frames } => {
                    #[cfg(feature = "benchmark-phonon-deferred-windowed")]
                    let ((mut timings, chapter, sentence_index, warning), registration) = metadata;
                    #[cfg(not(feature = "benchmark-phonon-deferred-windowed"))]
                    let (mut timings, chapter, sentence_index, warning) = metadata;
                    #[cfg(feature = "experimental-chapter-sleep-gate")]
                    let frames = {
                        let quiet = timeline.lock().ok().and_then(|mut shared|
                            shared.chapter_silence.remove(&(chapter, sentence_index))).unwrap_or(0);
                        let mut trim = 0;
                        if started && quiet > 0 {
                            let budget = chapter_sleep_runtime::chapter_silence_budget(job_id);
                            trim = budget.min(quiet).min(frames.saturating_sub(1));
                            log::info!("chapter_commit_compensated chapter={chapter} sentence={sentence_index} frames={trim} budget={budget} quiet={quiet}");
                        }
                        frames - trim
                    };
                    #[cfg(feature = "experimental-chapter-sleep-gate")]
                    if let Some(((previous_chapter, _), _)) = output_sentence {
                        if started && previous_chapter != chapter && submitted_frames == offset {
                            let pcm = match receive_event() {
                                Some(Ok(pcm_queue::Event::Pcm(pcm))) if !pcm.is_empty() => pcm,
                                Some(Err(e)) => { error = Some(e); break; }
                                _ => {
                                    if alive.load(Ordering::Acquire) { error = Some("Missing chapter audio".into()); }
                                    break;
                                }
                            };
                            let prefix_len = pcm.len().min(frames).min((rate as usize / 100).max(1));
                            let boundary = crate::chapter_sleep_gate::Boundary {
                                chapter: previous_chapter, next_chapter: Some(chapter), frame: offset,
                            };
                            match chapter_sleep_runtime::write_prefix(job_id, sleep_epoch, boundary, &pcm[..prefix_len], &alive) {
                                Ok(Some((frames, fallback))) => {
                                    submitted_prefix = frames;
                                    submitted_frames += frames as u64;
                                    boundary_pcm = Some(pcm);
                                    if fallback {
                                        if let Ok(mut shared) = timeline.lock() {
                                            shared.sleep_warning = Some("Could not guarantee the chapter timer stop. Playback may continue past the chapter.");
                                        }
                                    }
                                }
                                Ok(None) => break,
                                Err(e) => { error = Some(e); output_failed = true; break; }
                            }
                            log::info!("experimental_chapter_begin chapter={chapter} sentence={sentence_index}");
                        }
                    }
                    #[cfg(feature = "experimental-chapter-sleep-gate")]
                    { remaining_segment_pcm = frames - submitted_prefix; }
                    // Previous segment PCM and, at a chapter boundary, the
                    // first accepted prefix have been written to AudioTrack.
                    // Reads and logging perturb timing, and the playback head
                    // is an estimate, so this is not an audible-gap measure.
                    #[cfg(all(narrator_fast_cached_start, feature = "diagnostic-preload-timing"))]
                    log::info!("early_cache output_begin job={job_id} chapter={chapter} sentence={sentence_index} offset={offset} frames={frames} head={:?} underruns={:?}", if started { position_frames() } else { None }, if started { underrun_count() } else { None });
                    #[cfg(all(not(narrator_fast_cached_start), feature = "diagnostic-preload-timing"))]
                    log::info!("preload_contention output_begin job={job_id} chapter={chapter} sentence={sentence_index} offset={offset} frames={frames} head={:?} underruns={:?}", if started { position_frames() } else { None }, if started { underrun_count() } else { None });
                    #[cfg(feature = "benchmark-output-trace")]
                    if output_segments < 64 {
                        if let Some(id) = output_trace.as_deref() {
                            crate::benchmark::emit_repeated_for(id, "trace_output_segment", serde_json::json!({
                                "segment_index": output_segments,
                                "chapter": chapter, "sentence": sentence_index,
                                "boundary_frame": offset, "segment_frames": frames,
                                "sample_rate": rate,
                                "head_frame": if started { position_frames() } else { None },
                                "underruns": if started { underrun_count() } else { None },
                            }));
                        }
                        output_segments += 1;
                    }
                    for timing in &mut timings {
                        timing.start += offset;
                        timing.end += offset;
                    }
                    #[cfg(feature = "benchmark-leokani-primed-observe")]
                    if queued_count < 64 {
                        if let Some(id) = queued_trace.as_deref() {
                            crate::benchmark::emit_repeated_for(id, "experimental_primed_segment_queued", serde_json::json!({
                                "job": job_id, "chapter": chapter, "sentence": sentence_index,
                                "start_frame": offset, "end_frame": offset + frames as u64,
                                "words": timings.iter().map(|word| serde_json::json!({
                                    "source_start": word.source.start, "source_end": word.source.end,
                                    "start_frame": word.start, "end_frame": word.end,
                                })).collect::<Vec<_>>(),
                            }));
                            queued_count += 1;
                        }
                    }
                    let sentence_key = (chapter, sentence_index);
                    if output_sentence.is_none_or(|(key, _)| key != sentence_key) {
                        output_sentence = Some((sentence_key, offset));
                    }
                    let sentence_start = output_sentence.map_or(offset, |(_, start)| start);
                    if let Ok(mut shared) = timeline.lock() {
                        #[cfg(feature = "diagnostic-queue-audit")]
                        log::info!("queue_audit begin job={job_id} chapter={chapter} sentence={sentence_index}");
                        shared.queue.delivered((chapter, sentence_index));
                        shared.completion.begin((chapter, sentence_index), offset);
                        #[cfg(feature = "experimental-chapter-sleep-gate")]
                        { shared.submitted_frames = submitted_frames; }
                        let is_heading = progress_sink.book.chapters.get(chapter)
                            .and_then(|chapter| chapter.sentences.get(sentence_index))
                            .is_some_and(|sentence| sentence.block_type.as_deref() == Some("heading"));
                        // The silence for a failed sentence says nothing about reading pace.
                        let not_prose = is_heading || shared.queue.unspoken.contains(&(chapter, sentence_index));
                        shared.pace.begin_segment((chapter, sentence_index), frames as u64, rate, not_prose);
                        shared.segments.push(Segment {
                            start: offset,
                            end: offset + frames as u64,
                            sentence_start,
                            sample_rate: rate,
                            chapter,
                            sentence: sentence_index,
                            warning,
                        });
                        #[cfg(feature = "benchmark-phonon-deferred-windowed")]
                        if let Some(slot) = registration {
                            #[cfg(feature = "benchmark-phonon-startup-align")]
                            if first_begin { startup_gate.arm(slot.clone()); }
                            if !deferred_gate.register(&slot, deferred_align_gate::Key { chapter, sentence: sentence_index }, offset) {
                                if let Some(segment) = shared.segments.last_mut() { segment.warning = Some(PHONON_ALIGNMENT_WARNING); }
                                #[cfg(feature = "benchmark-phonon-startup-align")]
                                if first_begin { startup_gate.unavailable(); }
                            }
                        } else {
                            #[cfg(feature = "benchmark-phonon-startup-align")]
                            if first_begin { startup_gate.unavailable(); }
                        }
                        shared.words.extend(timings);
                    }
                    #[cfg(feature = "benchmark-phonon-startup-align")]
                    { first_begin = false; }
                    offset += frames as u64;
                }
                pcm_queue::Event::Pcm(pcm) => {
                    if !started {
                        #[cfg(feature = "benchmark-phonon-startup-align")]
                        {
                            // Hold only the first output until first alignment is
                            // published or the experimental wall-time cap expires.
                            // The wait takes no timeline/platform lock and does not
                            // resume a paused session.
                            let wait_started = std::time::Instant::now();
                            let outcome = startup_gate.wait(&alive, &deferred_output.allowed(), std::time::Duration::from_secs(10));
                            emit_playback_event!("startup_alignment_wait", serde_json::json!({
                                "outcome":format!("{outcome:?}"), "elapsed_ms":wait_started.elapsed().as_millis(),
                                "max_wait_ms":10000,
                            }));
                            if outcome == startup_align::Outcome::Cancelled { break; }
                        }
                        #[cfg(feature = "benchmark-phonon-startup-align")]
                        if !alive.load(Ordering::Acquire) { break; }
                        if let Err(e) = start(rate, job_id) {
                            error = Some(e);
                            output_failed = true;
                            break;
                        }
                        started = true;
                    }
                    // Generation's first PCM event can precede CTC alignment
                    // by seconds. Record the point where this build submits
                    // audio to AudioTrack, without claiming audible output.
                    #[cfg(feature = "diagnostic-preload-timing")]
                    if !diagnostic_output_announced {
                        log::info!("preload_contention first_output job={job_id}");
                        #[cfg(all(feature = "diagnostic-leokani-inference-threads", not(feature = "benchmark")))]
                        { underrun_baseline = underrun_count(); }
                        diagnostic_output_announced = true;
                    }
                    #[cfg(feature = "benchmark")]
                    if !output_announced {
                        #[cfg(feature = "benchmark-preload-contention")]
                        log::info!("preload_contention first_output job={job_id}");
                        underrun_baseline = underrun_count();
                        emit_playback_event!("first_output_write_start", serde_json::json!({
                            "samples": pcm.len(), "sample_rate": rate
                        }));
                        output_announced = true;
                    }
                    #[cfg(feature = "experimental-chapter-sleep-gate")]
                    let pcm = {
                        let pcm = &pcm[std::mem::take(&mut submitted_prefix)..];
                        let frames = pcm.len().min(remaining_segment_pcm);
                        remaining_segment_pcm -= frames;
                        &pcm[..frames]
                    };
                    if pcm.is_empty() { continue; }
                    match write(&pcm) {
                        Ok(true) => {
                            submitted_frames += pcm.len() as u64;
                            if let Ok(mut shared) = timeline.lock() { shared.submitted_frames = submitted_frames; }
                            #[cfg(feature = "benchmark-pipeline-first-write")]
                            if !first_write_signalled {
                                let _ = first_write_tx.try_send(());
                                first_write_signalled = true;
                            }
                        }
                        Ok(false) => {
                            error = Some("Audio interrupted or output failed".into());
                            output_failed = true;
                            break;
                        }
                        Err(e) => {
                            error = Some(e);
                            output_failed = true;
                            break;
                        }
                    }
                }
            }
        }
        // Unblock a producer waiting to send to a full bounded queue before
        // the scoped thread is joined on cancellation or output failure.
        drop(rx);
        producer_running.store(false, Ordering::Release);
        #[cfg(feature = "benchmark-phonon-deferred-windowed")]
        deferred_output.queue_closed(output_failed);
        #[cfg(feature = "diagnostic-leokani-inference-threads")]
        if started && voice == Voice::Leokani {
            log::info!("leokani_thread_study before_drain job={job_id} baseline={underrun_baseline:?} underruns={:?} frames={submitted_frames} alive={} failed={}",
                underrun_count(), alive.load(Ordering::Acquire), output_failed || error.is_some());
        }
        #[cfg(feature = "benchmark")]
        if started {
            let end = underrun_count();
            #[cfg(feature = "benchmark-output-trace")]
            if let Some(id) = output_trace.as_deref() {
                crate::benchmark::emit_repeated_for(id, "trace_output_end", serde_json::json!({
                    "segments_observed": output_segments, "boundary_frame": offset,
                    "sample_rate": rate, "head_frame": position_frames(), "underruns": end,
                    "session_alive": alive.load(Ordering::Acquire),
                    "output_failed": output_failed, "producer_error": error.is_some(),
                }));
            }
            let delta = underrun_baseline.zip(end)
                .and_then(|(start, end)| end.checked_sub(start))
                .filter(|delta| *delta >= 0);
            emit_playback_event!("output_underruns_before_drain", serde_json::json!({
                "baseline": underrun_baseline, "end": end, "delta": delta,
                "session_alive": alive.load(Ordering::Acquire),
                "output_failed": output_failed,
                "producer_error": error.is_some(),
            }));
        }
        let mut stop_error = None;
        let mut drain_requested = false;
        let finish = pcm_queue::finish_output(started, &alive, error.is_some(), output_failed, |drain| {
            drain_requested = drain;
            stop_error = stop(drain).err();
        });
        // A synthesis failure still drains earlier accepted audio. Preserve
        // the result separately from job success so a short final sentence
        // missed by the tracker is not lost after that successful drain.
        let fully_drained = progress_checkpoint::fully_drained(
            started, drain_requested, stop_error.is_none(), submitted_frames, offset,
        );
        let (_finish, combined_error) = drain_result::combine(
            alive.load(Ordering::Acquire), finish, error, stop_error,
        );
        #[cfg(feature = "benchmark-phonon-deferred-windowed")]
        deferred_output.drain_finished();
        error = combined_error;
        if fully_drained {
            if let Ok(mut shared) = timeline.lock() {
                // An error in a later, unpronounceable sentence does not make
                // an earlier fully prepared and drained sentence incomplete.
                // Never infer completion for a partial streamed sentence.
                if alive.load(Ordering::Acquire) && error.as_deref() == Some("no pronounceable text")
                    && shared.unpronounceable_sentence.is_some() {
                    if let Some((key, end)) = shared.segments.last().map(|segment|
                        ((segment.chapter, segment.sentence), segment.end)) {
                        let eligible = shared.queue.completion_eligible(key);
                        shared.completion.observe_submitted(submitted_frames, key, end, submitted_frames, eligible);
                    }
                }
                shared.completion.drained(submitted_frames, error.is_none() && alive.load(Ordering::Acquire));
            }
        }
        #[cfg(feature = "benchmark-short-stream")]
        emit_playback_event!("synthetic_short_drain_complete", serde_json::json!({
            "submitted_frames": offset, "started": started,
            "drain_completed": _finish, "error": error.as_ref(),
        }));
        tracking.store(false, Ordering::Release);
        let observed = tracker.join().ok().flatten();
        if let Ok(shared) = timeline.lock() {
            if let Some(last) = progress_checkpoint::select(
                alive.load(Ordering::Acquire), fully_drained, error.is_some(),
                shared.segments.last(), observed.as_ref(),
            ) {
                // A drain can succeed after synthesis fails partway through a
                // streamed sentence. Only the completion tracker can establish
                // whether this specific sentence reached a valid boundary.
                let finished = shared.completion.snapshot().contains(&(last.chapter, last.sentence));
                let _ = save_segment(&progress_sink, last, finished, &alive);
            }
        }
        error.map_or(Ok(()), Err)
    })
}
