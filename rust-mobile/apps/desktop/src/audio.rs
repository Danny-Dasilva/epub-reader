//! Native CPAL output and a bounded PCM producer. The audio callback never
//! performs inference, allocations, locking or blocking operations.
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};
use reader_audio::{pcm_ring, Consumer};
use reader_epub::Book;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        Arc, Mutex, MutexGuard, TryLockError,
    },
    time::{Duration, Instant},
};

/// Timing metadata is shared by stopped preparation and playback for one
/// book and voice configuration. It survives eviction of the actual PCM.
#[derive(Default)]
pub struct AudioDurations {
    entries: Mutex<crate::pace_estimate::CachedDurations>,
    revision: AtomicU64,
}

impl AudioDurations {
    pub fn in_range(&self, book: &Book, chapter: usize, range: Range<usize>) -> crate::pace_estimate::KnownDurations {
        self.entries.lock().map(|known| {
            known.in_range_with_text(chapter, range, |sentence| Self::sentence_bytes(book, chapter, sentence))
        }).unwrap_or_default()
    }

    pub fn chapter_and_narration(&self, book: &Book, chapter: usize, range: Range<usize>)
        -> (crate::pace_estimate::KnownDurations, crate::pace_estimate::KnownDurations) {
        let Ok(known) = self.entries.lock() else { return Default::default(); };
        let current = known.in_range_with_text(chapter, range, |sentence|
            Self::sentence_bytes(book, chapter, sentence));
        let narration = known.with_later_chapters_with_text(chapter, current, |chapter, sentence| {
            book.chapters.get(chapter).filter(|chapter| chapter.linear
                && reader_epub::speech_cursor::is_spoken_sentence(chapter, sentence))
                .map(|chapter| chapter.sentences[sentence].text.len())
        });
        (current, narration)
    }

    fn sentence_bytes(book: &Book, chapter: usize, sentence: usize) -> usize {
        book.chapters.get(chapter).and_then(|chapter| chapter.sentences.get(sentence))
            .map_or(0, |sentence| sentence.text.len())
    }

    pub fn revision(&self) -> u64 { self.revision.load(Ordering::Acquire) }

    fn record(&self, key: (usize, usize), frames: u64) {
        if let Ok(mut known) = self.entries.lock() {
            if known.record(key, frames, 24_000) { self.revision.fetch_add(1, Ordering::Release); }
        }
    }

    fn record_cache_limit(&self, key: (usize, usize), frames: u64) {
        if let Ok(mut known) = self.entries.lock() {
            if known.record_cache_limit(key, frames, 24_000) { self.revision.fetch_add(1, Ordering::Release); }
        }
    }
}

#[path = "../../android/src/leokani_chunk_mapping.rs"]
mod leokani_chunk_mapping;
#[path = "../../android/src/leokani_warning.rs"]
mod leokani_warning;
#[path = "../../android/src/phonon_long_stream.rs"]
mod phonon_long_stream;
#[path = "../../android/src/cache_timings.rs"]
mod cache_timings;
#[path = "prepared_speech.rs"]
mod prepared_speech;
pub use prepared_speech::{remove_saved_speech, SpeechLocation};

/// Validate source and sample boundaries before turning model timings into
/// display spans. Untimed or invalid audio remains playable without marks.
fn validated_model_words(sentence: &str, pcm: &[f32], prior: &mut usize,
    mut words: Vec<reader_tts::leokani::WordTiming>, complete_tail: bool) -> Option<Vec<(Range<usize>, Range<f64>)>> {
    if !cache_timings::valid_after(sentence, 0, pcm.len(), *prior,
        words.iter().map(|word| (word.source_bytes.clone(), word.samples.start as u64, word.samples.end as u64)))
        { return None; }
    let last = words.last_mut()?;
    *prior = last.source_bytes.end;
    if complete_tail {
        let span = last.samples.start as u64..last.samples.end as u64;
        last.samples.end = reader_audio::terminal_highlight::terminal_highlight_end(pcm, span, 24_000) as usize;
    }
    Some(words.into_iter().map(|word| (word.source_bytes,
        word.samples.start as f64 / 24_000. .. word.samples.end as f64 / 24_000.)).collect())
}

/// Timings a voice reported for its own PCM. Having none is normal for a pause.
fn own_words(sentence: &str, pcm: &[f32], words: Vec<reader_tts::leokani::WordTiming>, prior: &mut usize, last: bool)
    -> (Vec<(Range<usize>, Range<f64>)>, Option<String>) {
    if words.is_empty() { return (Vec::new(), None); }
    match validated_model_words(sentence, pcm, prior, words, last) {
        Some(words) => (words, None),
        None => (Vec::new(), Some("Word timing unavailable for this sentence.".into())),
    }
}

fn validated_alignment_words(sentence: &str, frames: usize,
    words: Vec<reader_align::DisplayWordAlignment>) -> Option<Vec<(Range<usize>, Range<f64>)>> {
    let mut check = Vec::with_capacity(words.len());
    for word in &words {
        let start = word.start_seconds * 24_000.;
        let end = word.end_seconds * 24_000.;
        if !start.is_finite() || !end.is_finite() || start < 0. || end < 0.
            || start > u64::MAX as f64 || end > u64::MAX as f64 { return None; }
        check.push((word.source.clone(), start.round() as u64, end.round() as u64));
    }
    if !cache_timings::valid(sentence, 0, frames, check) { return None; }
    Some(words.into_iter().map(|word| (word.source, word.start_seconds..word.end_seconds)).collect())
}

enum Voice {
    Sky { tts: reader_tts::sky_v3::SkyV3, frontend: reader_tts::espeak::Espeak },
    Phonon(reader_tts::Phonon),
    Paradee(reader_tts::Paradee),
    Mesm(Box<reader_tts::mesm::Mesm>),
    Leokani {
        tts: reader_tts::leokani::Leokani,
        frontend: reader_tts::espeak::Espeak,
        contextual: Option<reader_tts::g2p_context::ContextG2p>,
    },
}

/// Captured at playback start so changing the UI cannot change an active job.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum VoiceChoice {
    #[default]
    Phonon,
    Leokani,
    Sky,
    Paradee(reader_tts::paradee::Speaker),
    Mesm(reader_tts::mesm::Speaker),
}

/// Both the desktop resampler and word-timing conversion consume 24 kHz PCM.
/// Check the loaded model rather than assuming the model assets are compatible.
fn validate_voice_rate(choice: VoiceChoice, rate: u32) -> Result<(), String> {
    if rate == 24_000 {
        Ok(())
    } else {
        Err(format!(
            "{} outputs {rate} Hz; desktop playback requires 24000 Hz. Configure a compatible voice model.",
            choice.name()
        ))
    }
}

impl VoiceChoice {
    pub const PARADEE: Self = Self::Paradee(reader_tts::paradee::DEFAULT_SPEAKER);
    pub const MESM: Self = Self::Mesm(reader_tts::mesm::DEFAULT_SPEAKER);
    /// One entry per model, with its default speaker.
    pub const ALL: [Self; 5] = [Self::MESM, Self::PARADEE, Self::Phonon, Self::Leokani, Self::Sky];

    pub fn from_setting(value: Option<&str>) -> Result<Self, &'static str> {
        match value {
            None | Some("phonon") => Ok(Self::Phonon),
            Some("leokani") => Ok(Self::Leokani),
            Some("sky") => Ok(Self::Sky),
            Some("paradee") => Ok(Self::PARADEE),
            // Chotu was the voice before mesm-tts replaced it.
            Some("mesm" | "chotu") => Ok(Self::MESM),
            // "paradee:am_puck" selects a speaker.
            Some(value) => value.strip_prefix("mesm:").or_else(|| value.strip_prefix("chotu:"))
                .and_then(reader_tts::mesm::Speaker::from_id).map(Self::Mesm)
                .or_else(|| Self::PARADEE.speakers().into_iter().find(|voice| voice.setting() == value))
                .ok_or("NARRATOR_TTS_VOICE must be mesm, paradee, phonon, leokani, or sky"),
        }
    }
    /// The saved and environment-variable form accepted by `from_setting`.
    pub fn setting(self) -> String {
        match self {
            Self::PARADEE => "paradee".into(),
            Self::MESM => "mesm".into(),
            Self::Paradee(speaker) => format!("paradee:{}", speaker.id),
            Self::Mesm(speaker) => format!("mesm:{}", speaker.id),
            Self::Phonon => "phonon".into(),
            Self::Leokani => "leokani".into(),
            Self::Sky => "sky".into(),
        }
    }
    /// Every voice of the same model, or nothing for a single-speaker model.
    pub fn speakers(self) -> Vec<Self> {
        match self {
            Self::Paradee(_) => reader_tts::paradee::SPEAKERS.into_iter().map(Self::Paradee).collect(),
            Self::Mesm(_) => reader_tts::mesm::SPEAKERS.into_iter().map(Self::Mesm).collect(),
            _ => Vec::new(),
        }
    }
    pub fn speaker_label(self) -> Option<String> {
        let (name, accent) = match self {
            Self::Paradee(speaker) => (speaker.name, match speaker.locale {
                "en-us" => "US English", "en-gb" => "UK English", "hi" => "Hindi", "fr" => "French", _ => "Spanish",
            }),
            Self::Mesm(speaker) => return Some(speaker.label.into()),
            _ => return None,
        };
        Some(format!("{name} · {accent}"))
    }
    pub fn same_model(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
    /// Voices whose speech does not depend on the generation-speed setting.
    pub fn fixed_generation_speed(self) -> bool { matches!(self, Self::Phonon) }
    /// Voices that place words from the durations their model predicts, and so
    /// never need the acoustic aligner.
    pub fn times_own_words(self) -> bool {
        matches!(self, Self::Leokani | Self::Paradee(_) | Self::Mesm(_))
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Phonon => "Phonon",
            Self::Leokani => "Leokani",
            Self::Sky => "Sky v3",
            Self::Paradee(_) => "Paradee 8M v1.3",
            Self::Mesm(_) => "Mesm",
        }
    }
}

const SKY_FILES: [&str; 4] = ["config.json", "symbols.json", "onnx/duration.onnx", "onnx/decode.onnx"];

fn sky_provisioned() -> bool {
    std::env::var_os("NARRATOR_SKY_MODEL")
        .is_some_and(|dir| {
            let dir = Path::new(&dir);
            SKY_FILES.iter().all(|file| dir.join(file).is_file())
        })
        && crate::espeak_bundle::resolve().is_ok()
}

fn paradee_directory(model: &Path) -> PathBuf {
    std::env::var_os("NARRATOR_PARADEE_MODEL").map(PathBuf::from)
        .unwrap_or_else(|| model.parent().unwrap_or(model).join("paradee-8m-v1.3"))
}

const PARADEE_MODEL_FILES: [&str; 6] = [
    "paradee_int8.onnx", "config.json", "g2p.onnx", "g2p.json.gz", "us_gold.json", "us_silver.json",
];

fn mesm_directory(model: &Path) -> PathBuf {
    std::env::var_os("NARRATOR_MESM_MODEL").map(PathBuf::from)
        .unwrap_or_else(|| model.parent().unwrap_or(model).join("mesm-tts"))
}

/// The Paradee directory, once it holds what a speaker of `british` or US
/// English (or another Paradee language) needs.
fn paradee_assets(model: &Path, british: bool) -> Result<PathBuf, String> {
    let directory = paradee_directory(model);
    let dictionaries: &[&str] = if british { &reader_tts::paradee::BRITISH_DICTIONARIES } else { &[] };
    if PARADEE_MODEL_FILES.iter().chain(dictionaries).all(|file| directory.join(file).is_file()) { Ok(directory) }
    else { Err(format!("Paradee assets not found in {}; set NARRATOR_PARADEE_MODEL to the Paradee 8M v1.3 model directory", directory.display())) }
}

/// The mesm-tts directory and the Paradee directory it pronounces text with.
fn mesm_assets(model: &Path, speaker: reader_tts::mesm::Speaker) -> Result<(PathBuf, PathBuf), String> {
    let directory = mesm_directory(model);
    if !reader_tts::mesm::files(speaker).iter().all(|file| directory.join(file).is_file()) {
        return Err(format!("{} voice not found in {}; set NARRATOR_MESM_MODEL to the mesm-tts model directory", speaker.name, directory.display()));
    }
    Ok((directory, paradee_assets(model, false)?))
}

pub fn provisioned_voice(model: &Path) -> VoiceChoice {
    if mesm_assets(model, reader_tts::mesm::DEFAULT_SPEAKER).is_ok() {
        VoiceChoice::MESM
    } else if paradee_assets(model, false).is_ok() {
        VoiceChoice::PARADEE
    } else if sky_provisioned() {
        VoiceChoice::Sky
    } else {
        VoiceChoice::Phonon
    }
}

fn load_voice(choice: VoiceChoice, phonon_path: &Path, mut report: impl FnMut(Option<reader_tts::LoadStage>)) -> Result<Voice, String> {
    use reader_tts::LoadStage;
    let result = (|| match choice {
        VoiceChoice::Mesm(speaker) => {
            let (directory, frontend) = mesm_assets(phonon_path, speaker)?;
            report(Some(LoadStage { label: "Loading voice", completed: 0, total: 1 }));
            init_onnx()?;
            let voice = reader_tts::mesm::Mesm::load(&directory, speaker, &frontend).map_err(|error| error.to_string())?;
            validate_voice_rate(choice, reader_tts::mesm::SAMPLE_RATE)?;
            Ok(Voice::Mesm(Box::new(voice)))
        }
        VoiceChoice::Paradee(speaker) => {
            let directory = paradee_assets(phonon_path, speaker.locale == "en-gb")?;
            report(Some(LoadStage { label: "Loading Paradee", completed: 0, total: 1 }));
            init_onnx()?;
            let voice = reader_tts::Paradee::load_speaker(&directory, speaker).map_err(|error| error.to_string())?;
            validate_voice_rate(choice, voice.sample_rate())?;
            Ok(Voice::Paradee(voice))
        }
        VoiceChoice::Sky => {
            let dir = std::env::var_os("NARRATOR_SKY_MODEL").map(PathBuf::from)
                .ok_or("Set NARRATOR_SKY_MODEL to the Sky v3 model directory")?;
            if !SKY_FILES.iter().all(|file| dir.join(file).is_file()) {
                return Err(format!("Sky model files not found in {}; check NARRATOR_SKY_MODEL", dir.display()));
            }
            report(Some(LoadStage { label: "Loading Sky pronunciation", completed: 0, total: 4 }));
            init_onnx()?;
            let (library, data) = crate::espeak_bundle::resolve()?;
            let frontend = reader_tts::espeak::Espeak::load(library, data.as_deref()).map_err(|e| e.to_string())?;
            let tts = reader_tts::sky_v3::SkyV3::load_reporting(&dir, 4,
                |stage| report(Some(LoadStage { completed: stage.completed + 1, total: stage.total + 1, ..stage })))
                .map_err(|e| e.to_string())?;
            validate_voice_rate(choice, tts.sample_rate())?;
            Ok(Voice::Sky { tts, frontend })
        }
        VoiceChoice::Leokani => {
            let dir = std::env::var_os("NARRATOR_LEOKANI_MODEL")
                .map(PathBuf::from)
                .ok_or("Set NARRATOR_LEOKANI_MODEL to the Leokani model directory")?;
            if !dir.join("leokani-aligned.onnx").is_file() || !dir.join("config.json").is_file() {
                return Err(format!("Leokani model files not found in {}; check NARRATOR_LEOKANI_MODEL", dir.display()));
            }
            report(Some(LoadStage { label: "Loading Leokani pronunciation", completed: 0, total: 4 }));
            let (library, data) = crate::espeak_bundle::resolve()?;
            let frontend = reader_tts::espeak::Espeak::load(library, data.as_deref())
                .map_err(|e| e.to_string())?;
            let tts = reader_tts::leokani::Leokani::load_reporting(
                dir.join("leokani-aligned.onnx"),
                dir.join("config.json"),
                |stage| report(Some(LoadStage { completed: stage.completed + 1, total: stage.total + 2, ..stage })),
            )
            .map_err(|e| e.to_string())?;
            validate_voice_rate(choice, tts.sample_rate())?;
            report(Some(LoadStage { label: "Loading Leokani word context", completed: 3, total: 4 }));
            let contextual = reader_tts::g2p_context::ContextG2p::load(dir.join("g2p")).ok();
            Ok(Voice::Leokani {
                tts,
                frontend,
                contextual,
            })
        }
        VoiceChoice::Phonon => {
            if !phonon_path.join("model.q8.gguf").is_file() {
                return Err(format!("Phonon model not found in {}; set NARRATOR_PHONON_MODEL to its model directory", phonon_path.display()));
            }
            let engine = reader_tts::Phonon::load_reporting(phonon_path, |stage| report(Some(stage)))
                .map_err(|e| e.to_string())?;
            validate_voice_rate(choice, engine.sample_rate())?;
            Ok(Voice::Phonon(engine))
        }
    })();
    report(None);
    result
}

const NO_FRAME: u64 = u64::MAX;
const CLOCK_SLOTS: usize = 512;
// A canceled producer can still be inside non-preemptible model inference.
// Serialize output/model ownership to avoid overlapping voices on a fast seek.
static PLAYBACK_GATE: Mutex<()> = Mutex::new(());

fn acquire_playback<'a>(
    gate: &'a Mutex<()>,
    alive: &AtomicBool,
) -> Result<Option<MutexGuard<'a, ()>>, String> {
    while alive.load(Ordering::Acquire) {
        match gate.try_lock() {
            Ok(guard) => {
                return if alive.load(Ordering::Acquire) {
                    Ok(Some(guard))
                } else {
                    Ok(None)
                };
            }
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
            Err(TryLockError::Poisoned(_)) => return Err("Playback state unavailable".into()),
        }
    }
    Ok(None)
}

#[derive(Clone)]
struct Word {
    source: Range<usize>,
    start: u64,
    end: u64,
    asr_aligned: bool,
}
struct Sentence {
    chapter: usize,
    index: usize,
    start: u64,
    sentence_start: u64,
    end: u64,
    words: Vec<Word>,
    warning: Option<String>,
}

/// One ordered synthesis chunk or an end-of-sentence marker. Source word
/// timings remain relative to the exact unresampled PCM carried with it.
struct StagedChunk {
    chapter: usize,
    sentence: usize,
    mapped: Vec<(Range<usize>, Range<f64>)>,
    warning: Option<String>,
    asr_aligned: bool,
    heading: bool,
    finished: bool,
    book_end: bool,
}

const STAGING_BYTES: usize = 8 * 1024 * 1024;
const CHAPTER_CACHE_BYTES: usize = STAGING_BYTES / 2;
const CHAPTER_CACHE_SENTENCES: usize = 100;
const PROTECTED_START_SENTENCES: usize = 10;

struct CachedChunk {
    pcm: Vec<f32>,
    mapped: Vec<(Range<usize>, Range<f64>)>,
    warning: Option<String>,
    aligned: bool,
}

struct CachedSentence {
    chunks: Vec<CachedChunk>,
    aligned: bool,
    bytes: usize,
}

impl CachedChunk {
    fn cost(pcm: &[f32], word_capacity: usize, warning: Option<&String>) -> usize {
        std::mem::size_of::<Self>()
            .saturating_add(std::mem::size_of_val(pcm))
            .saturating_add(word_capacity.saturating_mul(std::mem::size_of::<(Range<usize>, Range<f64>)>()))
            .saturating_add(warning.map_or(0, String::capacity))
    }
}

struct SentenceCapture {
    chunks: Vec<CachedChunk>,
    bytes: usize,
    frames: u64,
    limit: usize,
}

impl SentenceCapture {
    fn new(limit: usize) -> Self {
        Self { chunks: Vec::new(), bytes: std::mem::size_of::<CachedSentence>(), frames: 0, limit }
    }

    fn add(&mut self, pcm: &[f32], mapped: Vec<(Range<usize>, Range<f64>)>, warning: Option<String>, aligned: bool) -> bool {
        if pcm.is_empty() { return true; }
        self.frames = self.frames.saturating_add(pcm.len() as u64);
        self.bytes = self.bytes.saturating_add(CachedChunk::cost(pcm, mapped.capacity(), warning.as_ref()));
        if self.bytes > self.limit { return false; }
        self.chunks.push(CachedChunk { pcm: pcm.to_vec(), mapped, warning, aligned });
        true
    }

    fn finish(self, aligned: bool) -> Option<CachedSentence> {
        (!self.chunks.is_empty() && self.bytes <= self.limit).then(|| CachedSentence {
            chunks: self.chunks.into_boxed_slice().into_vec(), aligned, bytes: self.bytes,
        })
    }
}

#[derive(Default)]
struct ChapterCache {
    ready: BTreeMap<usize, Arc<CachedSentence>>,
    unavailable: BTreeSet<usize>,
    oversized: BTreeSet<usize>,
    bytes: usize,
    preparing: Option<usize>,
    voice_loading: Option<reader_tts::LoadStage>,
    next: usize,
    earlier_next: usize,
    capacity_paused: bool,
    problem: Option<String>,
    alignment_warning: Option<String>,
    history: crate::preparation_history::PreparationHistory,
}

impl ChapterCache {
    fn admit(&mut self, start: usize, index: usize, sentence: Arc<CachedSentence>) -> bool {
        if sentence.bytes > CHAPTER_CACHE_BYTES { return false; }
        let needs_space = |cache: &Self| cache.ready.len() >= CHAPTER_CACHE_SENTENCES
            || cache.bytes + sentence.bytes > CHAPTER_CACHE_BYTES;
        if needs_space(self) {
            if index < start { return false; }
            let protected = start..start.saturating_add(PROTECTED_START_SENTENCES);
            let protected_bytes = self.ready.range(protected.clone()).map(|(_, sentence)| sentence.bytes).sum::<usize>();
            if protected_bytes + sentence.bytes > CHAPTER_CACHE_BYTES { return false; }
            // Keep nearby audio for immediate Play. Rotate the rest so a
            // full cache does not prevent preparation farther into the chapter.
            while needs_space(self) {
                let Some(victim) = self.ready.keys().copied().find(|index| !protected.contains(index)) else { return false; };
                if let Some(removed) = self.ready.remove(&victim) { self.bytes -= removed.bytes; }
            }
        }
        self.bytes += sentence.bytes;
        self.ready.insert(index, sentence);
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreparationMode { Full, Retry, RetryFailed }

pub struct ChapterPreload {
    pub chapter: usize,
    first: usize,
    start: usize,
    end: usize,
    mode: PreparationMode,
    pub running: AtomicBool,
    cache: Mutex<ChapterCache>,
}

pub struct ChapterPreparation {
    pub ready: Vec<(usize, bool)>,
    pub unavailable: Vec<usize>,
    pub oversized: Vec<usize>,
    pub preparing: Option<usize>,
    pub voice_loading: Option<reader_tts::LoadStage>,
    pub waiting: Range<usize>,
    pub earlier_waiting: Range<usize>,
    pub capacity_paused: bool,
    pub running: bool,
    pub retrying: bool,
    pub problem: Option<String>,
    pub history: crate::preparation_history::PreparationHistory,
}

impl ChapterPreload {
    pub fn new(chapter: usize, first: usize, start: usize, end: usize) -> Self {
        Self { chapter, first, start, end, mode: PreparationMode::Full, running: AtomicBool::new(true),
            cache: Mutex::new(ChapterCache { next: start, earlier_next: first, ..Default::default() }) }
    }

    pub fn cancel(&self) { self.running.store(false, Ordering::Release); }

    pub fn retry_from(&self, start: usize) -> Option<Self> {
        let cache = self.cache.lock().ok()?;
        if self.running.load(Ordering::Acquire) || start >= self.end { return None; }
        let mode = if cache.problem.is_some() {
            PreparationMode::Retry
        } else if !cache.unavailable.is_empty() {
            PreparationMode::RetryFailed
        } else { return None; };
        // Give the retry its own cancellation flag. The PCM is shared until
        // old playback and observation handles release the previous cache.
        Some(Self {
            chapter: self.chapter, first: self.first, start, end: self.end, mode, running: AtomicBool::new(true),
            cache: Mutex::new(ChapterCache {
                ready: cache.ready.clone(), unavailable: cache.unavailable.clone(), oversized: cache.oversized.clone(),
                bytes: cache.bytes, next: start, earlier_next: self.first, history: cache.history.clone(),
                alignment_warning: cache.alignment_warning.clone(), ..Default::default()
            }),
        })
    }

    fn begin_sentence(&self, sentence: usize) -> bool {
        let Ok(mut cache) = self.cache.lock() else { return false; };
        if sentence < self.start { cache.earlier_next = sentence + 1; }
        else { cache.next = sentence + 1; }
        if cache.ready.contains_key(&sentence) || cache.oversized.contains(&sentence) || (self.mode == PreparationMode::RetryFailed
            && !cache.unavailable.contains(&sentence)) { return false; }
        cache.preparing = Some(sentence);
        true
    }

    fn retain_sentence(&self, index: usize, sentence: Arc<CachedSentence>, durations: &AudioDurations) -> bool {
        let frames = sentence.chunks.iter().map(|chunk| chunk.pcm.len() as u64).sum();
        durations.record((self.chapter, index), frames);
        let Ok(mut cache) = self.cache.lock() else { return false; };
        cache.history.mark(self.chapter, index, sentence.aligned);
        let admitted = cache.admit(self.start, index, sentence);
        cache.unavailable.remove(&index);
        cache.preparing = None;
        admitted
    }

    fn pause_earlier_preparation(&self) {
        if let Ok(mut cache) = self.cache.lock() { cache.capacity_paused = true; }
    }

    pub fn snapshot(&self) -> Option<ChapterPreparation> {
        let cache = self.cache.lock().ok()?;
        let running = self.running.load(Ordering::Acquire);
        Some(ChapterPreparation {
            ready: cache.ready.iter().map(|(&index, sentence)| (index, sentence.aligned)).collect(),
            unavailable: cache.unavailable.iter().copied().collect(),
            oversized: cache.oversized.iter().copied().collect(),
            preparing: cache.preparing.filter(|_| running),
            voice_loading: cache.voice_loading.filter(|_| running),
            waiting: if running && self.mode == PreparationMode::Full { cache.next..self.end } else { self.end..self.end },
            earlier_waiting: if (running && self.mode == PreparationMode::Full) || cache.capacity_paused {
                cache.earlier_next..self.start
            } else { self.start..self.start },
            capacity_paused: cache.capacity_paused,
            running,
            retrying: running && self.mode != PreparationMode::Full,
            problem: cache.problem.clone(),
            history: cache.history.clone(),
        })
    }

    fn get(&self, key: (usize, usize)) -> Option<Arc<CachedSentence>> {
        if key.0 != self.chapter { return None; }
        self.cache.lock().ok()?.ready.get(&key.1).cloned()
    }

    fn staging_budget(&self) -> usize {
        STAGING_BYTES - self.cache.lock().map_or(CHAPTER_CACHE_BYTES, |cache| cache.bytes)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub chapter: usize,
    pub sentence: usize,
    pub word: Option<Range<usize>>,
    /// True only for a currently presented word from successful ASR alignment.
    pub word_asr_aligned: bool,
    /// Presented source frames since this sentence began, across chunks.
    pub elapsed_frames: u64,
    pub stream_frame: u64,
    pub sample_rate: u32,
}

#[derive(Default)]
struct ChapterBoundaryControl {
    boundaries: std::collections::BTreeMap<usize, u64>,
    target: Option<usize>,
    fired: bool,
    fired_revision: Option<u64>,
}

#[derive(Default)]
struct PlayedSentences {
    pending: VecDeque<(u64, (usize, usize))>,
    through: u64,
    history: Arc<crate::preparation_history::PlayedAudio>,
    last_completed: Option<(u64, (usize, usize))>,
}

impl PlayedSentences {
    fn observe(&mut self, through: u64) {
        self.through = self.through.max(through);
        while let Some(&(end, (chapter, sentence))) = self.pending.front().filter(|(end, _)| *end <= self.through) {
            self.pending.pop_front();
            Arc::make_mut(&mut self.history).mark(chapter, sentence);
            self.last_completed = Some((end, (chapter, sentence)));
        }
    }
}

#[derive(Default)]
struct OutputSentences {
    complete: std::collections::BTreeMap<(usize, usize), bool>,
    partial: Option<(usize, usize)>,
}

pub struct OutputQueueSnapshot {
    pub complete: Vec<((usize, usize), bool)>,
    pub partial: Option<(usize, usize)>,
}

#[derive(Default)]
pub struct PlaybackState {
    chapter_preload: Option<Arc<ChapterPreload>>,
    durations: Arc<AudioDurations>,
    chapter_gate: crate::chapter_output_gate::ChapterOutputGate,
    chapter_gate_active: AtomicBool,
    frame: AtomicU64,
    sample_rate: AtomicU32,
    max_presented: AtomicU64,
    #[cfg(test)]
    callback_consumed: AtomicU64,
    #[cfg(test)]
    callback_output_frames: AtomicU64,
    speed_percent: AtomicU32,
    timeline: Mutex<Vec<Sentence>>,
    /// Completed chapter boundaries discovered before the next chapter is
    /// submitted to the ring. This is per playback epoch and bounded.
    chapter_boundaries: Mutex<ChapterBoundaryControl>,
    output_sentences: Mutex<OutputSentences>,
    played_sentences: Mutex<PlayedSentences>,
    prepared_sentences: Mutex<std::collections::BTreeMap<(usize, usize), bool>>,
    preparation_history: Mutex<crate::preparation_history::PreparationHistory>,
    preparing: Mutex<Option<(usize, usize)>>,
    voice_loading: Mutex<Option<reader_tts::LoadStage>>,
    unpronounceable_sentence: Mutex<Option<(usize, usize)>>,
    output_drained: AtomicBool,
    output_waiting: AtomicBool,
    pace: Mutex<crate::pace_estimate::PaceEstimate>,
    warning: Mutex<Option<String>>,
    pub paused: AtomicBool,
    output_paused: AtomicBool,
    transport_lock: Mutex<()>,
    pause_revision: AtomicU64,
    volume_percent: AtomicU32,
}
impl PlaybackState {
    pub fn with_preparation(chapter_preload: Option<Arc<ChapterPreload>>, durations: Arc<AudioDurations>) -> Self {
        Self { chapter_preload, durations, ..Self::new() }
    }
    pub fn unpronounceable_sentence(&self) -> Option<(usize, usize)> {
        self.unpronounceable_sentence.lock().ok().and_then(|value| *value)
    }

    /// A terminal frontend error follows the last submitted sentence. Only
    /// advance to it after that sentence was fully prepared and presented.
    pub fn drained_unpronounceable_sentence(&self) -> Option<(usize, usize)> {
        if !self.output_drained.load(Ordering::Acquire) { return None; }
        let last = self.timeline.lock().ok()?.last().map(|s| (s.chapter, s.index))?;
        if !self.output_sentences.lock().ok()?.complete.contains_key(&last) { return None; }
        self.unpronounceable_sentence()
    }

    pub fn new() -> Self {
        Self {
            frame: AtomicU64::new(NO_FRAME),
            volume_percent: AtomicU32::new(100),
            ..Default::default()
        }
    }
    pub fn set_volume(&self, percent: u32) {
        self.volume_percent.store(percent.min(100), Ordering::Relaxed);
    }
    pub fn set_speed(&self, percent: u32) {
        if crate::playback_speed::valid(percent) { self.speed_percent.store(percent, Ordering::Release); }
    }
    /// A request made before discovery is held until the forwarder can arm
    /// the gate before exposing next-chapter samples. Requests and publication
    /// share a mutex; the real-time callback never takes it.
    pub fn request_chapter_gate(&self, chapter: usize) -> Result<(), String> {
        let mut control = self.chapter_boundaries.try_lock().map_err(|_| "Chapter timer is busy; try again")?;
        if control.target.is_some() { return Err("chapter gate already requested".into()); }
        if let Some(&frame) = control.boundaries.get(&chapter) {
            self.chapter_gate.try_arm(frame).map_err(|error| match error {
                crate::chapter_output_gate::ArmError::Busy => "Playback is changing; try again",
                crate::chapter_output_gate::ArmError::TooLate => "Too close to the end of the chapter; seek back and try again",
                crate::chapter_output_gate::ArmError::InvalidBoundary => "Chapter boundary is unavailable",
            })?;
        }
        control.target = Some(chapter);
        control.fired = false;
        control.fired_revision = None;
        self.chapter_gate_active.store(true, Ordering::Release);
        Ok(())
    }

    pub fn release_chapter_gate(&self) -> Result<(), String> {
        let mut control = self.chapter_boundaries.try_lock().map_err(|_| "Chapter timer is busy; try again")?;
        // Retract an unapplied timer-owned pause unless a later transport edit
        // replaced it. The device operation never holds this lock; if it is
        // already in flight the worker reconciles the new request afterwards.
        let _transport = self.transport_lock.try_lock().map_err(|_| "Playback is changing; try again")?;
        self.chapter_gate.try_disarm().map_err(|_| "Playback is changing; try again")?;
        if control.fired_revision == Some(self.pause_revision.load(Ordering::Acquire))
            && !self.output_paused.load(Ordering::Acquire) {
            self.set_paused_locked(false);
        }
        control.target = None;
        control.fired = false;
        control.fired_revision = None;
        self.chapter_gate_active.store(false, Ordering::Release);
        Ok(())
    }

    pub fn chapter_gate_finished(&self) -> bool {
        self.chapter_gate_active.load(Ordering::Acquire)
            && self.output_paused.load(Ordering::Acquire)
            && self.chapter_boundaries.try_lock().ok().is_some_and(|control| control.fired)
    }

    pub fn finished_chapter_boundary(&self, chapter: usize) -> Option<(u64, u32)> {
        if !self.chapter_gate_active.load(Ordering::Acquire) || !self.output_paused.load(Ordering::Acquire) { return None; }
        let control = self.chapter_boundaries.try_lock().ok()?;
        if !control.fired || control.target != Some(chapter) { return None; }
        Some((*control.boundaries.get(&chapter)?, self.sample_rate.load(Ordering::Acquire)))
    }

    pub fn chapter_gate_fired(&self) -> Result<bool, String> {
        self.chapter_boundaries.try_lock().map(|control| control.fired)
            .map_err(|_| "Chapter timer is busy; try again".into())
    }

    pub fn chapter_gate_active(&self) -> bool { self.chapter_gate_active.load(Ordering::Acquire) }

    fn record_chapter_boundary(&self, chapter: usize, frame: u64, alive: &AtomicBool, failed: &AtomicBool) -> bool {
        loop {
            if !alive.load(Ordering::Acquire) || failed.load(Ordering::Acquire) { return false; }
            let Ok(mut control) = self.chapter_boundaries.lock() else { return false; };
            control.boundaries.insert(chapter, frame);
            while control.boundaries.len() > 32 { control.boundaries.pop_first(); }
            if control.target != Some(chapter) { return true; }
            match self.chapter_gate.try_arm(frame) {
                Ok(()) => return true,
                Err(crate::chapter_output_gate::ArmError::Busy) => {
                    drop(control);
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(_) => return false,
            }
        }
    }
    /// Request a pause only after the gated final frame has been handed to
    /// output and its device timestamp has elapsed. Timer edits share the
    /// control mutex so a cancelled request cannot fire afterwards.
    fn pause_at_presented_chapter_boundary(&self, consumed: u64, last_end: u64, now: u64, resume_deadline: u64) -> bool {
        if !self.chapter_gate_active.load(Ordering::Acquire) { return false; }
        let Ok(mut control) = self.chapter_boundaries.lock() else { return false; };
        let Some(boundary) = control.target.and_then(|chapter| control.boundaries.get(&chapter).copied()) else { return false; };
        if control.fired || self.paused.load(Ordering::Acquire) || consumed != boundary
            || last_end == 0 || now < last_end.max(resume_deadline) { return false; }
        control.fired = true;
        control.fired_revision = Some(self.set_paused_with_revision(true));
        true
    }
    /// Only sentences whose synthesis and ring writes finished successfully.
    /// Limit retained completion markers to entries still in the timeline.
    fn mark_sentence_complete(&self, key: (usize, usize), asr_aligned: bool) {
        if let Ok(timeline) = self.timeline.lock() {
            if let Ok(mut submitted) = self.output_sentences.lock() {
                if submitted.partial == Some(key) { submitted.partial = None; }
                submitted.complete.retain(|key, _| timeline.iter().any(|entry| (entry.chapter, entry.index) == *key));
                if timeline.iter().any(|entry| (entry.chapter, entry.index) == key) { submitted.complete.insert(key, asr_aligned); }
            }
        }
    }
    fn mark_partial_submission(&self, key: (usize, usize)) {
        if let Ok(mut submitted) = self.output_sentences.lock() {
            submitted.partial = Some(key);
        }
    }
    fn discard_partial_submission(&self, key: (usize, usize)) {
        if let Ok(mut submitted) = self.output_sentences.lock() {
            if submitted.partial == Some(key) { submitted.partial = None; }
        }
    }
    pub fn output_queue_snapshot(&self) -> Option<OutputQueueSnapshot> {
        self.output_sentences.try_lock().ok().map(|submitted| OutputQueueSnapshot {
            complete: submitted.complete.iter().map(|(&key, &aligned)| (key, aligned)).collect(),
            partial: submitted.partial,
        })
    }
    #[cfg(test)]
    pub fn completed_sentences(&self) -> Option<Vec<((usize, usize), bool)>> {
        self.output_queue_snapshot().map(|submitted| submitted.complete)
    }
    pub fn prepared_sentences(&self) -> Option<Vec<((usize, usize), bool)>> {
        self.prepared_sentences.try_lock().ok().map(|prepared| prepared.iter().map(|(&key, &aligned)| (key, aligned)).collect())
    }
    fn register_sentence_end(&self, key: (usize, usize), end: u64) {
        if let Ok(mut played) = self.played_sentences.lock() {
            played.pending.push_back((end, key));
            let through = played.through;
            played.observe(through);
        }
        self.chapter_gate.seal_input(end);
    }
    fn record_played_through(&self, through: u64) {
        if let Ok(mut played) = self.played_sentences.lock() { played.observe(through); }
    }
    pub fn played_history(&self) -> Option<Arc<crate::preparation_history::PlayedAudio>> {
        self.played_sentences.try_lock().ok().map(|played| played.history.clone())
    }

    pub fn last_completed_boundary(&self) -> Option<((usize, usize), u64, u32)> {
        let (end, sentence) = self.played_sentences.try_lock().ok()?.last_completed?;
        Some((sentence, end, self.sample_rate.load(Ordering::Acquire)))
    }
    pub fn preparation_history(&self) -> Option<crate::preparation_history::PreparationHistory> {
        self.preparation_history.try_lock().ok().map(|history| history.clone())
    }
    pub fn preparing_sentence(&self) -> Option<Option<(usize, usize)>> {
        self.preparing.try_lock().ok().map(|preparing| *preparing)
    }

    pub fn voice_loading(&self) -> Option<Option<reader_tts::LoadStage>> {
        self.voice_loading.try_lock().ok().map(|stage| *stage)
    }
    pub fn output_waiting(&self) -> bool { self.output_waiting.load(Ordering::Acquire) }
    /// None means the producer is updating the estimate; keep the old UI value.
    pub fn estimated_sentence_ms(&self) -> Option<Option<u64>> {
        self.pace.try_lock().ok().map(|pace| pace.average_ms())
    }
    /// A quick pause/resume between monitor polls still resets the output
    /// watchdog; an atomic revision preserves those otherwise missed changes.
    pub fn set_paused(&self, paused: bool) {
        self.set_paused_with_revision(paused);
    }
    pub fn pause_for_visibility(&self) -> Option<u64> {
        let _transport = self.transport_lock.lock().unwrap_or_else(|error| error.into_inner());
        if self.paused.load(Ordering::Acquire) { return None; }
        Some(self.set_paused_locked(true))
    }

    /// A newer user or chapter-timer action may have claimed the pause.
    pub fn resume_after_visibility(&self, revision: u64) -> bool {
        let _transport = self.transport_lock.lock().unwrap_or_else(|error| error.into_inner());
        if self.pause_revision.load(Ordering::Acquire) != revision { return false; }
        self.set_paused_locked(false);
        true
    }

    fn set_paused_with_revision(&self, paused: bool) -> u64 {
        let _transport = self.transport_lock.lock().unwrap_or_else(|error| error.into_inner());
        self.set_paused_locked(paused)
    }
    fn set_paused_locked(&self, paused: bool) -> u64 {
        self.paused.store(paused, Ordering::Release);
        self.pause_revision.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
    }
    fn record_presented(&self, frame: Option<u64>) {
        if let Some(frame) = frame {
            self.max_presented.fetch_max(frame, Ordering::AcqRel);
        }
        self.frame.store(frame.unwrap_or(NO_FRAME), Ordering::Release);
    }
    pub fn snapshot(&self) -> (Option<Position>, Option<String>, Option<String>) {
        let frame = self.frame.load(Ordering::Acquire);
        let value = if frame == NO_FRAME {
            None
        } else {
            self.timeline.lock().ok().and_then(|mut timeline| {
                // Preserve a two-second history and the latest earlier segment.
                // Never advance the prune watermark on a regressing clock.
                let previous = self.max_presented.fetch_max(frame, Ordering::AcqRel);
                let rate = self.sample_rate.load(Ordering::Acquire);
                if frame >= previous && rate > 0 {
                    let cutoff = frame.saturating_sub(u64::from(rate) * 2);
                    let remove = timeline
                        .partition_point(|entry| entry.end <= cutoff)
                        .saturating_sub(1);
                    if remove > 0 {
                        timeline.drain(..remove);
                    }
                }
                let n = timeline.partition_point(|entry| entry.start <= frame);
                n.checked_sub(1)
                    .and_then(|i| timeline.get(i))
                    .filter(|entry| frame < entry.end)
                    .map(|entry| {
                        let word = entry
                            .words
                            .iter()
                            .find(|word| frame >= word.start && frame < word.end);
                        (Position {
                            chapter: entry.chapter,
                            sentence: entry.index,
                            word: word.map(|word| word.source.clone()),
                            word_asr_aligned: word.is_some_and(|word| word.asr_aligned),
                            elapsed_frames: frame.saturating_sub(entry.sentence_start),
                            stream_frame: frame,
                            sample_rate: rate,
                        }, entry.warning.clone())
                    })
            })
        };
        let (position, segment_warning) = value.map_or((None, None), |(position, warning)| (Some(position), warning));
        (position, self.warning.lock().ok().and_then(|value| value.clone()), segment_warning)
    }

    /// Checkpoint the latest sentence known to have begun presenting, even if
    /// it completed between UI polls. A frame at a segment's exact start does
    /// not establish that any of the new segment has been presented.
    pub fn last_presented_sentence(&self) -> Option<(usize, usize)> {
        let frame = self.frame.load(Ordering::Acquire);
        let previously_observed = self.max_presented.load(Ordering::Acquire);
        let frame = if frame == NO_FRAME { previously_observed } else { frame.max(previously_observed) };
        if frame == 0 { return None; }
        let timeline = self.timeline.lock().ok()?;
        let count = timeline.partition_point(|entry| entry.start < frame);
        count.checked_sub(1).and_then(|i| timeline.get(i)).map(|entry| (entry.chapter, entry.index))
    }

    pub fn drained_position(&self) -> Option<(u64, u32)> {
        if !self.output_drained.load(Ordering::Acquire) { return None; }
        let frames = self.played_sentences.lock().ok()?.through;
        Some((frames, self.sample_rate.load(Ordering::Acquire)))
    }
    fn warn(&self, message: String) {
        if let Ok(mut warning) = self.warning.lock() {
            *warning = Some(message);
        }
    }
}

/// Clear an in-flight indicator on success, cancellation and error paths.
struct PreparingSentence<'a>(&'a PlaybackState, (usize, usize));
impl<'a> PreparingSentence<'a> {
    fn new(state: &'a PlaybackState, key: (usize, usize)) -> Self {
        if let Ok(mut preparing) = state.preparing.lock() { *preparing = Some(key); }
        Self(state, key)
    }
}
impl Drop for PreparingSentence<'_> {
    fn drop(&mut self) {
        if let Ok(mut preparing) = self.0.preparing.lock() {
            if *preparing == Some(self.1) { *preparing = None; }
        }
    }
}

/// Each slot is seqlocked because a reader can inspect it while the callback
/// wraps. Timestamps use CPAL's own stream time base, not wall-clock time.
#[derive(Default)]
struct Slot {
    sequence: AtomicU64,
    playback_ns: AtomicU64,
    source_start: AtomicU64,
    source_end: AtomicU64,
    source_step: AtomicU64,
    length: AtomicU64,
}
struct Clock {
    slots: Box<[Slot]>,
    written: AtomicU64,
    last_end_ns: AtomicU64,
    consumed: AtomicU64,
    /// Submitted prefix seen by the last callback that ran short of input.
    waiting_for_source_at: AtomicU64,
    #[cfg(test)]
    output_frames: AtomicU64,
}
impl Clock {
    fn new() -> Self {
        Self {
            slots: (0..CLOCK_SLOTS).map(|_| Slot::default()).collect(),
            written: AtomicU64::new(0),
            last_end_ns: AtomicU64::new(0),
            consumed: AtomicU64::new(0),
            waiting_for_source_at: AtomicU64::new(NO_FRAME),
            #[cfg(test)]
            output_frames: AtomicU64::new(0),
        }
    }
    #[cfg(test)]
    fn record(&self, playback_ns: u64, content_frame: u64, length: u64, rate: u32) {
        self.record_rate(playback_ns, crate::live_rate::Rendered { source_start: content_frame * 4,
            source_end: (content_frame + length) * 4, output_frames: length as usize, step: 4 }, rate);
    }
    fn record_rate(&self, playback_ns: u64, rendered: crate::live_rate::Rendered, rate: u32) {
        let length = rendered.output_frames as u64;
        if length == 0 {
            return;
        }
        let count = self.written.load(Ordering::SeqCst);
        let slot = &self.slots[count as usize % CLOCK_SLOTS];
        slot.sequence
            .store(count.wrapping_mul(2).wrapping_add(1), Ordering::SeqCst);
        slot.playback_ns.store(playback_ns, Ordering::SeqCst);
        slot.source_start.store(rendered.source_start, Ordering::SeqCst);
        slot.source_end.store(rendered.source_end, Ordering::SeqCst);
        slot.source_step.store(u64::from(rendered.step), Ordering::SeqCst);
        slot.length.store(length, Ordering::SeqCst);
        slot.sequence
            .store(count.wrapping_mul(2).wrapping_add(2), Ordering::SeqCst);
        self.last_end_ns.store(
            playback_ns.saturating_add(length.saturating_mul(1_000_000_000) / u64::from(rate)),
            Ordering::SeqCst,
        );
        self.consumed.store(rendered.source_end / 4, Ordering::Release);
        #[cfg(test)]
        self.output_frames.fetch_add(length, Ordering::Relaxed);
        self.written.store(count.wrapping_add(1), Ordering::SeqCst);
    }
    #[cfg(test)]
    fn presented_after(&self, now_ns: u64, rate: u32, minimum: u64) -> Option<u64> {
        self.sample_after(now_ns, rate, minimum).0
    }
    /// Active source position and the confirmed source-frame prefix. An
    /// expired output slot still establishes its end during an audio gap.
    fn sample_after(&self, now_ns: u64, rate: u32, minimum: u64) -> (Option<u64>, Option<u64>) {
        let written = self.written.load(Ordering::SeqCst);
        let mut through: Option<u64> = None;
        for back in 0..written.saturating_sub(minimum).min(CLOCK_SLOTS as u64) {
            let index = written - back - 1;
            let slot = &self.slots[index as usize % CLOCK_SLOTS];
            let expected = index.wrapping_mul(2).wrapping_add(2);
            if slot.sequence.load(Ordering::SeqCst) != expected {
                continue;
            }
            let start = slot.playback_ns.load(Ordering::SeqCst);
            let frame = slot.source_start.load(Ordering::SeqCst);
            let end = slot.source_end.load(Ordering::SeqCst);
            let step = slot.source_step.load(Ordering::SeqCst);
            let len = slot.length.load(Ordering::SeqCst);
            if slot.sequence.load(Ordering::SeqCst) != expected {
                continue;
            }
            if now_ns < start {
                continue;
            }
            let elapsed = (now_ns - start) as u128 * rate as u128 / 1_000_000_000;
            if elapsed < len as u128 {
                let rendered = crate::live_rate::Rendered { source_start: frame, source_end: end,
                    output_frames: len as usize, step: step as u8 };
                let active = rendered.source_at_output(elapsed as usize).map(|source| source / 4);
                return (active, through.max(active));
            }
            through = through.max(Some(end / 4));
        }
        (None, through)
    }
}

// Abort only after two uninterrupted minutes of unpaused queued output with
// no content callback progress. Model loading and slow synthesis with no queued
// audio are not timed. A pause transition invalidates the previous observation.
const OUTPUT_STALL_TIMEOUT: Duration = Duration::from_secs(120);

fn waiting_for_output(queued: u64, consumed: u64, done: bool, last_end: u64, now: u64, resume_deadline: u64) -> bool {
    queued > consumed || (done && queued > 0 && (last_end == 0 || now < last_end.max(resume_deadline)))
}

fn waiting_for_preparation(queued: u64, waiting_at: u64, done: bool, last_end: u64, now: u64, resume_deadline: u64) -> bool {
    queued > 0 && queued == waiting_at && !done && last_end > 0
        && now.saturating_sub(last_end.max(resume_deadline)) >= crate::playback_status::PREPARATION_WAIT_DELAY.as_nanos() as u64
}

#[derive(Default)]
struct OutputStallWatchdog {
    since: Option<Duration>,
    progress: u64,
    pause_revision: u64,
}
impl OutputStallWatchdog {
    fn stalled(&mut self, now: Duration, pending: bool, paused: bool, revision: u64, progress: u64) -> bool {
        if !pending || paused || revision != self.pause_revision || progress != self.progress {
            self.since = None;
            self.progress = progress;
            self.pause_revision = revision;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        now.saturating_sub(since) >= OUTPUT_STALL_TIMEOUT
    }
}

fn advance_gain(current: f32, target: f32, step: f32) -> f32 {
    if current < target { (current + step).min(target) } else { (current - step).max(target) }
}

fn write_scaled<T: SizedSample + FromSample<f32>>(
    output: &mut [T], channels: usize, samples: &[f32], target: f32, step: f32, gain: &mut f32,
) {
    for (frame, &sample) in output.chunks_mut(channels).zip(samples) {
        *gain = advance_gain(*gain, target, step);
        for value in frame { *value = T::from_sample(sample * *gain); }
    }
}

fn fill<T: SizedSample + FromSample<f32>>(
    data: &mut [T],
    channels: usize,
    rate: u32,
    consumer: &mut Consumer,
    gate: &crate::chapter_output_gate::ChapterOutputGate,
    clock: &Clock,
    info: &cpal::OutputCallbackInfo,
    volume_percent: u32,
    current_gain: &mut f32,
    converter: &mut crate::live_rate::LiveRate,
    speed_percent: u32,
    input_finished: bool,
    failed: &AtomicBool,
) -> bool {
    let start = info.timestamp().playback.as_nanos().min(u64::MAX as u128) as u64;
    let mut scratch = [0f32; 256];
    let mut output_offset = 0usize;
    let mut short_of_input = false;
    let target_gain = volume_percent.min(100) as f32 / 100.;
    // A five millisecond linear transition avoids an abrupt sample jump
    // when volume or mute changes; this does not alter the playback clock.
    let gain_step = 200. / rate as f32;
    for output in data.chunks_mut(256 * channels) {
        let frames = output.len() / channels;
        let segment = gate.try_render_live(consumer, converter, &mut scratch[..frames], speed_percent, input_finished);
        let stamp = start
            .saturating_add((output_offset as u64).saturating_mul(1_000_000_000) / u64::from(rate));
        short_of_input = matches!(&segment, Ok(Some(rendered)) if rendered.output_frames < frames);
        match segment {
            Ok(Some(rendered)) => clock.record_rate(stamp, rendered, rate),
            Ok(None) => {},
            Err(_) => { failed.store(true, Ordering::Release); }
        }
        output_offset += frames;
        write_scaled(output, channels, &scratch[..frames], target_gain, gain_step, current_gain);
    }
    short_of_input
}

/// Finite, windowed-sinc resampling on worker thread; output carries exact frame
/// count so alignment times map to the actual device-rate timeline.
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return input.to_vec();
    }
    let count = ((input.len() as u128 * to as u128 + from as u128 / 2) / from as u128) as usize;
    let cutoff = 0.48_f64 * (to as f64 / from as f64).min(1.);
    (0..count)
        .map(|n| {
            let position = n as f64 * from as f64 / to as f64;
            let center = position.floor() as isize;
            let mut sample = 0.;
            let mut weight = 0.;
            for i in center - 16..=center + 16 {
                let x = position - i as f64;
                if x.abs() > 16. {
                    continue;
                }
                let sinc = if x.abs() < 1e-12 {
                    2. * cutoff
                } else {
                    (2. * std::f64::consts::PI * cutoff * x).sin() / (std::f64::consts::PI * x)
                };
                let window = 0.5 + 0.5 * (std::f64::consts::PI * x / 16.).cos();
                let w = sinc * window;
                if i >= 0 && (i as usize) < input.len() {
                    sample += input[i as usize] as f64 * w;
                    weight += w;
                }
            }
            (sample / weight.max(1e-12)) as f32
        })
        .collect()
}

fn output_error_is_fatal(kind: cpal::ErrorKind) -> bool {
    // CPAL's ALSA worker prepares and restarts the stream after an xrun.
    // It reports a separate error if preparation fails.
    !cfg!(target_os = "linux") || kind != cpal::ErrorKind::Xrun
}

fn preferred_alsa_period(rate: u32, supported: &cpal::SupportedBufferSize) -> Option<u32> {
    // Speech can tolerate two periods of about 40 ms. Requesting the period
    // explicitly leaves more room for scheduling while synthesis is running.
    let cpal::SupportedBufferSize::Range { min, max } = supported else { return None; };
    let period = rate.div_ceil(25).next_power_of_two();
    (rate != 0 && (*min..=*max).contains(&period)).then_some(period)
}

fn source_word_frames(samples: Range<f64>, offset: u64, end: u64, rate: u32) -> Option<Range<u64>> {
    let start = offset + (samples.start * f64::from(rate)).round() as u64;
    let stop = (offset + (samples.end * f64::from(rate)).round() as u64).min(end);
    (start < stop).then_some(start..stop)
}

fn init_onnx() -> Result<(), String> {
    let runtime = std::env::var_os("ORT_DYLIB_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            #[cfg(target_os = "windows")]
            {
                PathBuf::from("onnxruntime.dll")
            }
            #[cfg(target_os = "macos")]
            {
                PathBuf::from("libonnxruntime.dylib")
            }
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            {
                PathBuf::from("libonnxruntime.so")
            }
        });
    ort::init_from(runtime).map(|builder| builder.commit()).map_err(|e| format!("ONNX Runtime unavailable: {e}"))?;
    Ok(())
}

fn alignment_directory(model: &Path) -> PathBuf {
    std::env::var_os("NARRATOR_ALIGNMENT_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| model.parent().unwrap_or(model).join("wav2vec2-ctc"))
}

fn load_aligner(model: &Path, warn: impl Fn(String)) -> Option<reader_align::Wav2VecAligner> {
    let dir = alignment_directory(model);
    if !dir.join("model_int8.onnx").is_file() || !dir.join("vocab.json").is_file() {
        warn(format!(
            "Word alignment model not installed at {}",
            dir.display()
        ));
        return None;
    }
    if let Err(error) = init_onnx() { warn(error); return None; }
    match reader_align::Wav2VecAligner::load(dir.join("model_int8.onnx"), dir.join("vocab.json")) {
        Ok(aligner) => Some(aligner),
        Err(e) => {
            warn(format!("Word alignment unavailable: {e}"));
            None
        }
    }
}

fn synthesize_sentence(
    voice: &mut Voice,
    aligner: &mut Option<reader_align::Wav2VecAligner>,
    text: &str,
    generation_speed: f32,
    precise_word_timing: bool,
    running: impl Fn() -> bool,
    mut submit: impl FnMut(&[f32], Vec<(Range<usize>, Range<f64>)>, Option<String>, bool) -> bool,
) -> Result<Option<bool>, String> {
    let mut asr_aligned = false;
    match voice {
        Voice::Leokani { tts, frontend, contextual } => {
            let phonemized = if let Some(piece) = contextual.as_mut().and_then(|g| g.phrase_words(text).ok()) {
                reader_tts::espeak::Phonemized { phonemes: piece.phonemes, provenance: Some(piece.words.into_iter().map(|word| reader_tts::leokani::WordMapping { source_bytes: word.source, phoneme_bytes: word.phonemes }).collect()), provenance_complete: true }
            } else { frontend.phonemize_with_provenance(text).map_err(|e| e.to_string())? };
            // Match the Android reader: the native tokenizer drops
            // unknown phoneme graphemes, so flag possible omitted
            // speech on the presented sentence without stopping it.
            let unsupported_phonemes = tts.has_unsupported_phonemes(&phonemized.phonemes);
            if tts.token_count(&phonemized.phonemes) <= 400 {
                let audio = tts.synthesize_phonemes(&phonemized.phonemes, generation_speed).map_err(|e| e.to_string())?;
                let mapped = match (&audio.token_timings, &phonemized.provenance) {
                    (Some(tokens), Some(words)) => reader_tts::leokani::map_words_partial(
                        text, &phonemized.phonemes, audio.pcm.len(), tokens, words).ok(),
                    _ => None,
                };
                let incomplete = !phonemized.provenance_complete || mapped.as_ref().is_none_or(|words| words.omitted_source_ranges > 0);
                let words = mapped.and_then(|words| validated_model_words(text, &audio.pcm, &mut 0, words.words,
                    !unsupported_phonemes && !incomplete));
                let warning = leokani_warning::message(unsupported_phonemes, incomplete || words.is_none()).map(str::to_owned);
                let words = words.unwrap_or_default();
                if !submit(&audio.pcm, words, warning, false) { return Ok(None); }
                return Ok(Some(false));
            }
            let mut prior_source_end = 0;
            let progress = tts.stream_phonemes_chunked_audio_fallback(text, &phonemized.phonemes, generation_speed, phonemized.provenance.as_deref(), |chunk, verified| {
                let mapped = leokani_chunk_mapping::best_effort(text, &phonemized.phonemes,
                    chunk.phoneme_bytes.clone(), &chunk.audio, phonemized.provenance.as_deref(), verified);
                let incomplete = !phonemized.provenance_complete || mapped.as_ref().is_none_or(|words| words.omitted_source_ranges > 0);
                let terminal = chunk.phoneme_bytes.end == phonemized.phonemes.len();
                let words = mapped.and_then(|words| validated_model_words(text, &chunk.audio.pcm, &mut prior_source_end, words.words,
                    terminal && !unsupported_phonemes && !incomplete));
                let warning = leokani_warning::message(unsupported_phonemes, incomplete || words.is_none()).map(str::to_owned);
                let words = words.unwrap_or_default();
                Ok(submit(&chunk.audio.pcm, words, warning, false))
            }).map_err(|e| e.to_string())?;
            if !progress.completed { return Ok(None); }
        }
        Voice::Sky { tts, frontend } => {
            let mut stream = phonon_long_stream::LongStream::new(phonon_long_stream::ALIGN_LIMIT_FRAMES);
            let mut stream_error = None;
            let completed = tts.stream_text(text, generation_speed as f64,
                |text| frontend.phonemize_sky(text),
                &running,
                |samples, _, _| match stream.push_cancellable(samples,
                    &running,
                    |chunk| submit(chunk, Vec::new(), precise_word_timing.then(|| "Word timing unavailable for this Sky sentence.".into()), false)) {
                    Ok(accepted) => accepted,
                    Err(error) => { stream_error = Some(error); false }
                }).map_err(|error| format!("Sky synthesis failed: {error}"))?;
            if let Some(error) = stream_error { return Err(error.into()); }
            if !completed || !running() { return Ok(None); }
            if let Some(pcm) = stream.finish() {
                let mut warning = None;
                let words = if precise_word_timing {
                    let aligned = reader_tts::sky_transcript::candidate_words(text, |text| frontend.phonemize_sky(text)).ok()
                        .and_then(|words| {
                            let words = words.into_iter().map(|word| reader_align::SpokenWord { spoken: word.spoken, source: word.source }).collect::<Vec<_>>();
                            aligner.as_mut()?.align_24khz(&pcm, &words).ok()
                                .and_then(|words| reader_align::merge_display_intervals(&words).ok())
                        }).and_then(|words| validated_alignment_words(text, pcm.len(), words));
                    if aligned.as_ref().is_none_or(Vec::is_empty) { warning = Some("Word timing unavailable for this Sky sentence.".into()); }
                    aligned.unwrap_or_default()
                } else { Vec::new() };
                asr_aligned = !words.is_empty();
                if !submit(&pcm, words, warning, asr_aligned) { return Ok(None); }
            }
        }
        Voice::Paradee(engine) => {
            let speech = engine.synthesize(text, generation_speed)
                .map_err(|error| format!("Paradee synthesis failed: {error}"))?;
            if !running() { return Ok(None); }
            let (words, warning) = own_words(text, &speech.pcm, speech.words, &mut 0, true);
            if !submit(&speech.pcm, words, warning, false) { return Ok(None); }
        }
        Voice::Mesm(engine) => {
            let speech = engine.synthesize(text, generation_speed)
                .map_err(|error| format!("Speech synthesis failed: {error}"))?;
            if !running() { return Ok(None); }
            let (words, warning) = own_words(text, &speech.pcm, speech.words, &mut 0, true);
            if !submit(&speech.pcm, words, warning, false) { return Ok(None); }
        }
        Voice::Phonon(engine) => {
            let mut pcm = Vec::new();
            engine.stream(text, |chunk| {
                if !running() {
                    return false;
                }
                pcm.extend_from_slice(chunk);
                true
            })
            .map_err(|e| e.to_string())?;
            if !running() {
                return Ok(None);
            }
            let mut warning = None;
            let words = if aligner.is_some() {
                match reader_tts::transcript::normalize_with_source_ranges(text) {
                    Ok(v) => v
                        .into_iter()
                        .map(|w| reader_align::SpokenWord {
                            spoken: w.spoken,
                            source: w.source,
                        })
                        .collect::<Vec<_>>(),
                    Err(e) => {
                        warning = Some(format!("Some words could not be aligned: {e}"));
                        Vec::new()
                    }
                }
            } else { Vec::new() };
            let aligned = match (aligner.as_mut(), words.is_empty()) {
                (Some(aligner), false) => match aligner
                    .align_24khz(&pcm, &words)
                    .and_then(|aligned| reader_align::merge_display_intervals(&aligned))
                {
                    Ok(value) => value,
                    Err(e) => {
                        warning = Some(format!("Some words could not be aligned: {e}"));
                        Vec::new()
                    }
                },
                _ => Vec::new(),
            };
            let had_alignment = !aligned.is_empty();
            let words = validated_alignment_words(text, pcm.len(), aligned);
            if had_alignment && words.is_none() { warning = Some("Some words in this sentence cannot be highlighted.".into()); }
            let words = words.unwrap_or_default();
            asr_aligned = !words.is_empty() && warning.is_none();
            if !submit(&pcm, words, warning, asr_aligned) { return Ok(None); }
        }
    }
    Ok(Some(asr_aligned))
}

pub fn prepare_chapter(
    path: PathBuf,
    voice_choice: VoiceChoice,
    book: Arc<Book>,
    preload: Arc<ChapterPreload>,
    durations: Arc<AudioDurations>,
    generation_percent: u32,
    precise_word_timing: bool,
    storage: Option<Arc<SpeechLocation>>,
) {
    let running = || preload.running.load(Ordering::Acquire);
    let result = (|| {
        let Some(_guard) = acquire_playback(&PLAYBACK_GATE, &preload.running)? else {
            return Ok(());
        };
        let saved = prepared_speech::PreparedSpeech::open(storage, &path, voice_choice, generation_percent, precise_word_timing);
        let mut engine = None;
        use reader_epub::speech_cursor::SpeechCursor;
        let ahead = SpeechCursor::new(&book, preload.chapter, preload.start).take(preload.end - preload.start);
        let earlier = SpeechCursor::new(&book, preload.chapter, preload.first).take(preload.start - preload.first);
        for sentence in ahead.chain(earlier) {
            if !running() { break; }
            if !preload.begin_sentence(sentence.sentence) { continue; }
            let position = (preload.chapter, sentence.sentence);
            let key = saved.as_ref().map(|saved| saved.key(position, sentence.text));
            if let Some(cached) = saved.as_ref().zip(key.as_ref()).and_then(|(saved, key)| saved.read(position, key, sentence.text)) {
                if !running() { break; }
                preload.retain_sentence(sentence.sentence, Arc::new(cached), &durations);
                continue;
            }
            // A fully saved chapter can prepare without initializing any
            // inference sessions. Cold entries keep the normal loading UI.
            if engine.is_none() {
                let voice = load_voice(voice_choice, &path, |stage| {
                    if let Ok(mut cache) = preload.cache.lock() { cache.voice_loading = stage; }
                })?;
                if !running() { break; }
                let aligner = if precise_word_timing && !voice_choice.times_own_words() {
                    load_aligner(&path, |message| {
                        if let Ok(mut cache) = preload.cache.lock() { cache.alignment_warning = Some(message); }
                    })
                } else { None };
                engine = Some((voice, aligner));
            }
            let (voice, aligner) = engine.as_mut().expect("voice loaded above");
            let mut capture = SentenceCapture::new(CHAPTER_CACHE_BYTES);
            let result = synthesize_sentence(voice, aligner, sentence.text,
                generation_percent as f32 / 100., precise_word_timing, running,
                |pcm, mapped, warning, aligned| running() && capture.add(pcm, mapped, warning, aligned));
            if !running() { break; }
            if capture.bytes > CHAPTER_CACHE_BYTES {
                durations.record_cache_limit((preload.chapter, sentence.sentence), capture.frames);
                if let Ok(mut cache) = preload.cache.lock() {
                    cache.oversized.insert(sentence.sentence);
                    cache.unavailable.remove(&sentence.sentence);
                    cache.preparing = None;
                }
                continue;
            }
            match result {
                Ok(Some(aligned)) if !capture.chunks.is_empty() => {
                    let complete = Arc::new(capture.finish(aligned).expect("complete chapter audio fits"));
                    let retained = preload.retain_sentence(sentence.sentence, complete.clone(), &durations);
                    let earlier = sentence.sentence < preload.start;
                    // Save the forward pass first. Earlier audio may use
                    // remaining disk space without evicting those records.
                    let stored = saved.as_ref().zip(key).is_some_and(|(saved, key)|
                        running() && saved.save(position, key, &complete, !earlier, running));
                    if earlier && !retained && !stored {
                        if running() { preload.pause_earlier_preparation(); }
                        break;
                    }
                }
                Err(error) if error != "no pronounceable text" => return Err(error),
                Err(_) | Ok(Some(_)) => {
                    if let Ok(mut cache) = preload.cache.lock() {
                        cache.unavailable.insert(sentence.sentence);
                        cache.preparing = None;
                    }
                }
                Ok(None) => {
                    if let Ok(mut cache) = preload.cache.lock() { cache.preparing = None; }
                }
            }
        }
        Ok(())
    })();
    if let Ok(mut cache) = preload.cache.lock() {
        if running() { cache.problem = result.err(); }
        cache.preparing = None;
    }
    preload.cancel();
}

#[cfg(test)]
pub fn stream_audio(
    path: PathBuf, voice_choice: VoiceChoice, book: Arc<Book>, start_chapter: usize,
    start_sentence: usize, alive: Arc<AtomicBool>, shared: Arc<PlaybackState>,
) -> Result<(), String> {
    stream_audio_at_speed(path, voice_choice, book, start_chapter, start_sentence, alive, shared, 100)
}

#[cfg(test)]
pub fn stream_audio_at_speed(
    path: PathBuf,
    voice_choice: VoiceChoice,
    book: Arc<Book>,
    start_chapter: usize,
    start_sentence: usize,
    alive: Arc<AtomicBool>,
    shared: Arc<PlaybackState>,
    generation_percent: u32,
) -> Result<(), String> {
    stream_audio_with_timing(path, voice_choice, book, start_chapter, start_sentence, alive, shared, generation_percent, true, 100, None)
}

pub fn stream_audio_with_timing(
    path: PathBuf, voice_choice: VoiceChoice, book: Arc<Book>, start_chapter: usize,
    start_sentence: usize, alive: Arc<AtomicBool>, shared: Arc<PlaybackState>,
    generation_percent: u32, precise_word_timing: bool, playback_percent: u32,
    storage: Option<Arc<SpeechLocation>>,
) -> Result<(), String> {
    if !crate::generation_speed::valid(generation_percent) { return Err("Invalid generation speed".into()); }
    if !crate::playback_speed::valid(playback_percent) { return Err("Invalid playback speed".into()); }
    let _ = shared.speed_percent.compare_exchange(0, playback_percent, Ordering::AcqRel, Ordering::Acquire);
    let generation_speed = generation_percent as f32 / 100.;
    let Some(_playback_guard) = acquire_playback(&PLAYBACK_GATE, &alive)? else {
        return Ok(());
    };
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("No native audio output device available")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let format = supported.sample_format();
    let preferred_period = cfg!(target_os = "linux")
        .then(|| preferred_alsa_period(supported.sample_rate(), supported.buffer_size())).flatten();
    let config: cpal::StreamConfig = supported.into();
    let rate = config.sample_rate;
    let channels = config.channels as usize;
    if rate == 0 || channels == 0 {
        return Err("Invalid audio output configuration".into());
    }
    shared.sample_rate.store(rate, Ordering::Release);
    let done = Arc::new(AtomicBool::new(false));
    let clock = Arc::new(Clock::new());
    let failed = Arc::new(AtomicBool::new(false));
    let produced = Arc::new(AtomicU64::new(0));
    let recovered_underruns = Arc::new(AtomicU64::new(0));
    let open_stream = |config: cpal::StreamConfig| {
        let (producer, mut consumer) = pcm_ring(131_072);
        let mut converter = crate::live_rate::LiveRate::pitch_preserving(rate);
        let callback_done = done.clone();
        let callback_alive = alive.clone();
        let callback_clock = clock.clone();
        let callback_volume = shared.clone();
        let mut current_gain = shared.volume_percent.load(Ordering::Relaxed).min(100) as f32 / 100.;
        let callback_produced = produced.clone();
        let callback_render_failure = failed.clone();
        let callback_failure = failed.clone();
        let callback_underruns = recovered_underruns.clone();
        macro_rules! build {
            ($sample:ty) => {
                device.build_output_stream(
                    config,
                    move |data: &mut [$sample], info| {
                        if !callback_alive.load(Ordering::Acquire) {
                            data.fill(<$sample as cpal::Sample>::EQUILIBRIUM);
                            return;
                        }
                        // At non-unit speeds the converter may hold a small
                        // tail in the ring until more input arrives.
                        let queued = callback_produced.load(Ordering::Acquire);
                        let short_of_input = fill(
                            data,
                            channels,
                            rate,
                            &mut consumer,
                            &callback_volume.chapter_gate,
                            &callback_clock,
                            info,
                            callback_volume.volume_percent.load(Ordering::Relaxed),
                            &mut current_gain,
                            &mut converter,
                            callback_volume.speed_percent.load(Ordering::Acquire),
                            callback_done.load(Ordering::Acquire),
                            &callback_render_failure,
                        );
                        callback_clock.waiting_for_source_at.store(
                            if short_of_input { queued } else { NO_FRAME }, Ordering::Release);
                        #[cfg(test)]
                        {
                            callback_volume.callback_consumed.store(callback_clock.consumed.load(Ordering::Acquire), Ordering::Release);
                            callback_volume.callback_output_frames.store(callback_clock.output_frames.load(Ordering::Acquire), Ordering::Release);
                        }
                    },
                    move |error| {
                        if output_error_is_fatal(error.kind()) {
                            callback_failure.store(true, Ordering::Release);
                        } else {
                            callback_underruns.fetch_add(1, Ordering::Relaxed);
                        }
                    },
                    None,
                )
            };
        }
        let stream = match format {
            SampleFormat::F32 => build!(f32),
            SampleFormat::F64 => build!(f64),
            SampleFormat::I8 => build!(i8),
            SampleFormat::I16 => build!(i16),
            SampleFormat::I32 => build!(i32),
            SampleFormat::I64 => build!(i64),
            SampleFormat::U8 => build!(u8),
            SampleFormat::U16 => build!(u16),
            SampleFormat::U32 => build!(u32),
            SampleFormat::U64 => build!(u64),
            _ => return Err(cpal::Error::with_message(
                cpal::ErrorKind::UnsupportedConfig, format!("Unsupported audio sample format: {format:?}"))),
        }?;
        Ok((stream, producer))
    };
    let (stream, mut producer) = if let Some(period) = preferred_period {
        let mut preferred = config.clone();
        preferred.buffer_size = cpal::BufferSize::Fixed(period);
        // Some ALSA plugins advertise ranges without accounting for their
        // combined period and buffer constraints. Retry with their default.
        open_stream(preferred).or_else(|_| open_stream(config))
    } else {
        open_stream(config)
    }.map_err(|error| error.to_string())?;
    if std::env::var_os("NARRATOR_DESKTOP_NULL_SMOKE").is_some() {
        if let Ok(frames) = stream.buffer_size() { eprintln!("Native output period: {frames} frames at {rate} Hz."); }
    }
    let initially_paused = shared.paused.load(Ordering::Acquire);
    shared.output_paused.store(initially_paused, Ordering::Release);
    std::thread::scope(|scope| {
        let done_worker = done.clone();
        let produced_worker = produced.clone();
        let budget = shared.chapter_preload.as_ref().map_or(STAGING_BYTES, |cache| cache.staging_budget());
        let (stage_tx, stage_rx) = crate::prefetch_stage::channel::<StagedChunk>(budget);
        let allowed = Arc::new(AtomicBool::new(true));
        let output_alive = alive.clone();
        let output_allowed = allowed.clone();
        let output_failed = failed.clone();
        let output_state = shared.clone();
        let forwarder = scope.spawn(move || {
            let mut offset = 0u64;
            let mut current_key = None;
            let mut sentence_start = 0u64;
            crate::prefetch_stage::forward(stage_rx, &output_alive, &output_allowed,
                |chunk| (chunk.chapter, chunk.sentence),
                |chunk, pcm| {
                    let key = (chunk.chapter, chunk.sentence);
                    if chunk.book_end {
                        if let Some((chapter, _)) = current_key {
                            if !output_state.record_chapter_boundary(chapter, offset, &output_alive, &output_failed) {
                                return crate::prefetch_stage::OutputResult::FailedBeforeBegin;
                            }
                        }
                        return crate::prefetch_stage::OutputResult::Complete;
                    }
                    if chunk.finished {
                        if current_key == Some(key) && offset > sentence_start {
                            output_state.register_sentence_end(key, offset);
                        }
                        output_state.mark_sentence_complete(key, chunk.asr_aligned);
                        if let Ok(mut prepared) = output_state.prepared_sentences.lock() { prepared.remove(&key); }
                        return crate::prefetch_stage::OutputResult::Complete;
                    }
                    if current_key != Some(key) {
                        if let Some((previous_chapter, _)) = current_key {
                            if previous_chapter != chunk.chapter {
                                // Publish before any PCM from the next chapter
                                // is written, including when the ring is full.
                                if !output_state.record_chapter_boundary(previous_chapter, offset, &output_alive, &output_failed) {
                                    return crate::prefetch_stage::OutputResult::FailedBeforeBegin;
                                }
                            }
                        }
                        current_key = Some(key); sentence_start = offset;
                    }
                    let output = resample(pcm, 24_000, rate);
                    let end = offset.saturating_add(output.len() as u64);
                    if !output.is_empty() {
                        if let Ok(mut pace) = output_state.pace.lock() {
                            pace.begin_segment(key, output.len() as u64, rate, chunk.heading);
                        }
                    }
                    let words = chunk.mapped.into_iter().filter_map(|(source, samples)| {
                        let frames = source_word_frames(samples, offset, end, rate)?;
                        Some(Word { source, start: frames.start, end: frames.end, asr_aligned: chunk.asr_aligned })
                    }).collect();
                    if let Ok(mut timeline) = output_state.timeline.lock() {
                        timeline.push(Sentence { chapter: chunk.chapter, index: chunk.sentence, start: offset,
                            sentence_start, end, words, warning: chunk.warning });
                    }
                    let mut written = 0;
                    while written < output.len() && output_alive.load(Ordering::Acquire) && !output_failed.load(Ordering::Acquire) {
                        let count = producer.push(&output[written..]);
                        written += count;
                        if count > 0 {
                            produced_worker.store(offset.saturating_add(written as u64), Ordering::Release);
                            if offset == sentence_start && written == count {
                                output_state.mark_partial_submission(key);
                            }
                        }
                        if count == 0 { std::thread::sleep(Duration::from_millis(4)); }
                    }
                    offset += written as u64;
                    produced_worker.store(offset, Ordering::Release);
                    if written == output.len() && output_alive.load(Ordering::Acquire) && !output_failed.load(Ordering::Acquire) {
                        crate::prefetch_stage::OutputResult::Complete
                    } else { crate::prefetch_stage::OutputResult::FailedAfterBegin }
                },
                |error| output_state.warn(error),
                |key| {
                    output_state.discard_partial_submission(key);
                    if let Ok(mut prepared) = output_state.prepared_sentences.lock() { prepared.remove(&key); }
                });
            done_worker.store(true, Ordering::Release);
        });
        let active = alive.clone();
        let worker_failed = failed.clone();
        let target = shared.clone();
        let producer_allowed = allowed.clone();
        let handle = scope.spawn(move || -> Result<(), String> {
            let saved = prepared_speech::PreparedSpeech::open(storage, &path, voice_choice, generation_percent, precise_word_timing);
            let mut engine = None;
            if let Some(cache) = target.chapter_preload.as_ref().and_then(|preload| preload.cache.lock().ok()) {
                if let Some(warning) = cache.alignment_warning.clone() { target.warn(warning); }
            }
            'produce: {
            for sentence in
                reader_epub::speech_cursor::SpeechCursor::new(&book, start_chapter, start_sentence)
            {
                if !active.load(Ordering::Acquire) || worker_failed.load(Ordering::Acquire) {
                    break 'produce;
                }
                let heading = book.chapters.get(sentence.chapter).and_then(|chapter| chapter.sentences.get(sentence.sentence))
                    .is_some_and(|sentence| sentence.block_type.as_deref() == Some("heading"));
                // Admission is bounded by the shared prefetch transport. An
                // oversized chunk is forwarded alone before synthesis resumes.
                let mut source_frames = 0u64;
                let mut submit = |pcm: &[f32], mapped: Vec<(Range<usize>, Range<f64>)>, warning: Option<String>, asr_aligned: bool| -> bool {
                    let metadata_bytes = mapped.capacity().saturating_mul(std::mem::size_of::<(Range<usize>, Range<f64>)>())
                        .saturating_add(warning.as_ref().map_or(0, String::capacity))
                        .saturating_add(std::mem::size_of::<StagedChunk>());
                    let chunk = StagedChunk { chapter: sentence.chapter, sentence: sentence.sentence, mapped, warning,
                        asr_aligned, heading, finished: false, book_end: false };
                    let sent = crate::prefetch_stage::sentence(&stage_tx, chunk, pcm.to_vec(), metadata_bytes, &active, &producer_allowed);
                    if sent { source_frames = source_frames.saturating_add(pcm.len() as u64); }
                    sent
                };
                let finish = |asr_aligned: bool, source_frames| -> bool {
                    let key = (sentence.chapter, sentence.sentence);
                    // Publish before sending the ordered marker, so the output
                    // thread can never remove a marker before it is inserted.
                    if let Ok(mut prepared) = target.prepared_sentences.lock() { prepared.insert(key, asr_aligned); }
                    let marker = StagedChunk { chapter: key.0, sentence: key.1, mapped: Vec::new(), warning: None,
                        asr_aligned, heading, finished: true, book_end: false };
                    let sent = crate::prefetch_stage::sentence(&stage_tx, marker, Vec::new(), std::mem::size_of::<StagedChunk>(), &active, &producer_allowed);
                    if sent {
                        target.durations.record(key, source_frames);
                        if let Ok(mut history) = target.preparation_history.lock() { history.mark(key.0, key.1, asr_aligned); }
                    }
                    if !sent { if let Ok(mut prepared) = target.prepared_sentences.lock() { prepared.remove(&key); } }
                    sent
                };
                let key = (sentence.chapter, sentence.sentence);
                let saved_key = saved.as_ref().map(|disk| disk.key(key, sentence.text));
                let cached = target.chapter_preload.as_ref().and_then(|cache| cache.get(key))
                    .or_else(|| {
                        let (disk, record_key) = saved.as_ref().zip(saved_key.as_ref())?;
                        disk.read(key, record_key, sentence.text).map(Arc::new)
                    });
                if let Some(cached) = cached {
                    if !cached.chunks.iter().all(|chunk| submit(&chunk.pcm, chunk.mapped.clone(), chunk.warning.clone(), chunk.aligned))
                        || !finish(cached.aligned, source_frames) { break 'produce; }
                    continue;
                }
                let _preparing = PreparingSentence::new(&target, key);
                if engine.is_none() {
                    let voice = load_voice(voice_choice, &path, |stage| {
                        if let Ok(mut loading) = target.voice_loading.lock() { *loading = stage; }
                    })?;
                    if !active.load(Ordering::Acquire) || worker_failed.load(Ordering::Acquire) { break 'produce; }
                    let aligner = if precise_word_timing && !voice_choice.times_own_words() {
                        load_aligner(&path, |message| target.warn(message))
                    } else { None };
                    engine = Some((voice, aligner));
                }
                let (voice, aligner) = engine.as_mut().expect("voice loaded above");
                let mut capture = saved_key.map(|_| SentenceCapture::new(prepared_speech::CAPTURE_LIMIT));
                let result = synthesize_sentence(voice, aligner, sentence.text,
                    generation_speed, precise_word_timing,
                    || active.load(Ordering::Acquire) && !worker_failed.load(Ordering::Acquire),
                    |pcm, mapped, warning, aligned| {
                        if capture.as_mut().is_some_and(|capture|
                            !capture.add(pcm, mapped.clone(), warning.clone(), aligned)) {
                            capture = None;
                        }
                        submit(pcm, mapped, warning, aligned)
                    });
                let asr_aligned = match result {
                    Ok(Some(asr_aligned)) => asr_aligned,
                    Ok(None) => break 'produce,
                    Err(error) => {
                        if error == "no pronounceable text" {
                            if let Ok(mut failed) = target.unpronounceable_sentence.lock() {
                                *failed = Some((sentence.chapter, sentence.sentence));
                            }
                        }
                        return Err(error);
                    }
                };
                if !finish(asr_aligned, source_frames) { break 'produce; }
                if let Some(((disk, record_key), entry)) = saved.as_ref().zip(saved_key)
                    .zip(capture.and_then(|capture| capture.finish(asr_aligned))) {
                    disk.enqueue(key, record_key, Arc::new(entry));
                }
            }
            // This marker is ordered after all complete sentences. Failure,
            // cancellation or a partial chunk exits the block without it.
            let end = StagedChunk { chapter: 0, sentence: 0, mapped: Vec::new(), warning: None,
                asr_aligned: false, heading: false, finished: false, book_end: true };
            let _ = crate::prefetch_stage::sentence(&stage_tx, end, Vec::new(),
                std::mem::size_of::<StagedChunk>(), &active, &producer_allowed);
            }
            Ok(())
        });
        let mut paused = initially_paused;
        let mut output_started = false;
        let mut min_clock = 0;
        let mut pause_remaining = 0u64;
        let mut resume_deadline = 0u64;
        let mut transition_error = None;
        let mut stalled_output = false;
        let start_time = Instant::now();
        let mut watchdog = OutputStallWatchdog::default();
        let mut first_audio_wait = crate::playback_status::PreparationWait::default();
        while alive.load(Ordering::Acquire) && !failed.load(Ordering::Acquire) {
            // Inference can fail after earlier chunks were accepted. Let the
            // output drain those samples before joining and reporting the error.
            if forwarder.is_finished() && !done.load(Ordering::Acquire) {
                if produced.load(Ordering::Acquire) == 0 {
                    break;
                }
                done.store(true, Ordering::Release);
            }
            let want_pause = shared.paused.load(Ordering::Acquire);
            if !output_started {
                // Keep a preparing or initially paused session off the device.
                // Some backends reject pause before the PCM has started.
                paused = want_pause;
                shared.output_paused.store(paused, Ordering::Release);
                let input_done = done.load(Ordering::Acquire);
                let queued = produced.load(Ordering::Acquire);
                if input_done && queued == 0 { break; }
                if paused || queued == 0 {
                    let preparing = shared.preparing_sentence().flatten().is_some()
                        && shared.voice_loading() == Some(None);
                    shared.output_waiting.store(
                        first_audio_wait.observe(0, queued, paused, preparing, Instant::now()),
                        Ordering::Release,
                    );
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                }
                if let Err(e) = stream.play() {
                    transition_error = Some(e.to_string());
                    break;
                }
                output_started = true;
            } else if want_pause != paused {
                // Platform calls may block. Never hold the transport lock
                // across them: later requests remain responsive and the next
                // loop reconciles them with the applied device state.
                if want_pause {
                    if let Err(e) = stream.pause() {
                        transition_error = Some(e.to_string());
                        break;
                    }
                    let now = stream.now().as_nanos().min(u64::MAX as u128) as u64;
                    pause_remaining = clock
                        .last_end_ns
                        .load(Ordering::SeqCst)
                        .max(resume_deadline)
                        .saturating_sub(now);
                    min_clock = clock.written.load(Ordering::SeqCst);
                } else {
                    let now = stream.now().as_nanos().min(u64::MAX as u128) as u64;
                    resume_deadline = now.saturating_add(pause_remaining);
                    shared.frame.store(NO_FRAME, Ordering::Release);
                    if let Err(e) = stream.play() {
                        transition_error = Some(e.to_string());
                        break;
                    }
                }
                paused = want_pause;
                shared.output_paused.store(paused, Ordering::Release);
            }
            if paused {
                shared.output_waiting.store(false, Ordering::Release);
                watchdog.stalled(start_time.elapsed(), false, true, shared.pause_revision.load(Ordering::Acquire), clock.consumed.load(Ordering::Acquire));
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            let now = stream.now().as_nanos().min(u64::MAX as u128) as u64;
            let (active_frame, presented_through) = clock.sample_after(now, rate, min_clock);
            shared.record_presented(active_frame);
            if let Some(through) = presented_through { shared.record_played_through(through); }
            let queued = produced.load(Ordering::Acquire);
            let consumed = clock.consumed.load(Ordering::Acquire);
            let waiting_at = clock.waiting_for_source_at.load(Ordering::Acquire);
            let last = clock.last_end_ns.load(Ordering::Acquire);
            if shared.pause_at_presented_chapter_boundary(consumed, last, now, resume_deadline) {
                continue;
            }
            let input_done = done.load(Ordering::Acquire);
            shared.output_waiting.store(
                waiting_for_preparation(queued, waiting_at, input_done, last, now, resume_deadline),
                Ordering::Release,
            );
            let pending = waiting_for_output(queued, consumed, input_done, last, now, resume_deadline);
            let revision = shared.pause_revision.load(Ordering::Acquire);
            if watchdog.stalled(start_time.elapsed(), pending, shared.paused.load(Ordering::Acquire), revision, consumed)
                && revision == shared.pause_revision.load(Ordering::Acquire)
                && !shared.paused.load(Ordering::Acquire)
                && consumed == clock.consumed.load(Ordering::Acquire)
            {
                stalled_output = true;
                break;
            }
            if done.load(Ordering::Acquire)
                && produced.load(Ordering::Acquire) > 0
                && last > 0
                && now >= last
            {
                // A producer may have queued samples not consumed by the output
                // yet; require the final content frame to have reached a callback.
                let total = produced.load(Ordering::Acquire);
                if consumed >= total && now >= clock.last_end_ns.load(Ordering::SeqCst).max(resume_deadline) {
                    shared.record_played_through(total);
                    shared.output_drained.store(true, Ordering::Release);
                    break;
                }
            }
            if forwarder.is_finished()
                && (!done.load(Ordering::Acquire) || produced.load(Ordering::Acquire) == 0)
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        alive.store(false, Ordering::Release);
        if output_started { let _ = stream.pause(); }
        let underruns = recovered_underruns.load(Ordering::Relaxed);
        if underruns > 0 {
            eprintln!("Native playback reported {underruns} recoverable ALSA underruns.");
        }
        let result = handle
            .join()
            .map_err(|_| "Speech producer panicked".to_string())?;
        forwarder.join().map_err(|_| "Audio prefetch forwarder panicked".to_string())?;
        if let Some(error) = transition_error {
            return Err(format!("Audio pause/resume failed: {error}"));
        }
        if stalled_output {
            return Err("Audio output stopped making progress for two minutes".into());
        }
        if failed.load(Ordering::Acquire) {
            return Err("Audio output failed or device changed".into());
        }
        result?;
        if produced.load(Ordering::Acquire) == 0 {
            return Err("Speech produced no audio".into());
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn alsa_period_prefers_supported_power_of_two_near_forty_ms() {
        use cpal::SupportedBufferSize::{Range, Unknown};
        let ordinary = Range { min: 32, max: 8192 };
        assert_eq!(super::preferred_alsa_period(44_100, &ordinary), Some(2048));
        assert_eq!(super::preferred_alsa_period(48_000, &ordinary), Some(2048));
        assert_eq!(super::preferred_alsa_period(96_000, &ordinary), Some(4096));
        assert_eq!(super::preferred_alsa_period(48_000, &Range { min: 32, max: 1024 }), None);
        assert_eq!(super::preferred_alsa_period(48_000, &Unknown), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_recoverable_alsa_underruns_leave_the_output_running() {
        assert!(!super::output_error_is_fatal(cpal::ErrorKind::Xrun));
        assert!(super::output_error_is_fatal(cpal::ErrorKind::DeviceNotAvailable));
        assert!(super::output_error_is_fatal(cpal::ErrorKind::BackendError));
    }
    #[test]
    fn chapter_cache_keeps_start_audio_and_rotates_within_the_staging_allowance() {
        use super::{CachedSentence, ChapterPreload, CHAPTER_CACHE_BYTES, STAGING_BYTES};
        use std::sync::Arc;
        let preload = ChapterPreload::new(2, 0, 5, 50);
        let sentence = |bytes| Arc::new(CachedSentence { chunks: Vec::new(), aligned: false, bytes });
        {
            let mut cache = preload.cache.lock().unwrap();
            cache.admit(5, 5, sentence(CHAPTER_CACHE_BYTES / 2));
            cache.admit(5, 15, sentence(CHAPTER_CACHE_BYTES / 2));
            cache.admit(5, 16, sentence(CHAPTER_CACHE_BYTES / 2 + 1));
            assert_eq!(cache.ready.keys().copied().collect::<Vec<_>>(), [5, 15]);
            cache.admit(5, 17, sentence(CHAPTER_CACHE_BYTES / 2));
            assert_eq!(cache.ready.keys().copied().collect::<Vec<_>>(), [5, 17]);
            assert!(!cache.admit(5, 4, sentence(1)), "earlier audio cannot evict upcoming audio");
        }
        preload.cancel();
        let progress = preload.snapshot().unwrap();
        assert!(progress.waiting.is_empty());
        assert_eq!(progress.ready, [(5, false), (17, false)]);
        assert!(preload.get((2, 5)).is_some());
        assert!(preload.get((3, 5)).is_none());
        assert_eq!(preload.staging_budget(), STAGING_BYTES - CHAPTER_CACHE_BYTES);
    }

    #[test]
    fn saved_position_counts_the_earlier_queue_separately_from_the_forward_track() {
        use super::{CachedSentence, ChapterPreload};
        use std::sync::Arc;
        let preload = ChapterPreload::new(0, 1, 3, 5);
        let starting = preload.snapshot().unwrap();
        assert_eq!(starting.waiting, 3..5);
        assert_eq!(starting.earlier_waiting.len(), 2);
        assert!(preload.cache.lock().unwrap().admit(3, 3, Arc::new(CachedSentence { chunks: Vec::new(), aligned: false, bytes: 8 })));
        assert!(!preload.begin_sentence(3));
        assert_eq!(preload.snapshot().unwrap().waiting, 4..5);
        assert!(preload.begin_sentence(4));
        assert!(preload.begin_sentence(1));
        let earlier = preload.snapshot().unwrap();
        assert!(earlier.waiting.is_empty());
        assert_eq!(earlier.earlier_waiting.len(), 1);
        assert_eq!(earlier.preparing, Some(1));
        preload.cancel();
        assert!(preload.snapshot().unwrap().earlier_waiting.is_empty());
    }

    #[test]
    fn chapter_retry_shares_retained_pcm_and_retries_failures_across_the_chapter() {
        use super::{CachedSentence, ChapterPreload};
        use std::sync::Arc;
        let preload = ChapterPreload::new(0, 0, 0, 8);
        {
            let mut cache = preload.cache.lock().unwrap();
            cache.admit(0, 1, Arc::new(CachedSentence { chunks: Vec::new(), aligned: true, bytes: 128 }));
            cache.unavailable.extend([0, 3]);
        }
        assert!(preload.retry_from(1).is_none(), "an active job cannot be retried");
        preload.cancel();
        assert!(preload.retry_from(4).is_some(), "earlier failures are part of the same chapter plan");
        let retry = preload.retry_from(1).unwrap();
        assert!(retry.snapshot().unwrap().retrying);
        assert!(Arc::ptr_eq(&preload.get((0, 1)).unwrap(), &retry.get((0, 1)).unwrap()));
        assert_eq!(retry.staging_budget(), preload.staging_budget());
        assert!(!retry.begin_sentence(1));
        assert!(!retry.begin_sentence(2));
        assert!(retry.begin_sentence(3));
        let started = retry.snapshot().unwrap();
        assert_eq!(started.preparing, Some(3));
        assert!(started.waiting.is_empty());
        assert_eq!(started.unavailable, [0, 3]);
        assert_eq!(preload.snapshot().unwrap().preparing, None);
        assert!(retry.begin_sentence(0));
        assert_eq!(retry.snapshot().unwrap().preparing, Some(0));

        preload.cache.lock().unwrap().problem = Some("Model unavailable".into());
        let retry = preload.retry_from(1).unwrap();
        assert!(!retry.begin_sentence(1));
        assert!(retry.begin_sentence(2), "a whole-job retry prepares missing audio beyond known failures");
        assert_eq!(retry.snapshot().unwrap().problem, None);
    }

    #[test]
    fn chapter_boundary_history_is_bounded_per_playback() {
        let state = super::PlaybackState::new();
        let alive = std::sync::atomic::AtomicBool::new(true);
        let failed = std::sync::atomic::AtomicBool::new(false);
        for chapter in 0..40 { assert!(state.record_chapter_boundary(chapter, chapter as u64 * 100, &alive, &failed)); }
        let control = state.chapter_boundaries.lock().unwrap();
        let boundaries = &control.boundaries;
        assert_eq!(boundaries.len(), 32);
        assert!(!boundaries.contains_key(&7));
        assert_eq!(boundaries.get(&8), Some(&800));
        assert_eq!(boundaries.get(&39), Some(&3900));
    }
    #[test]
    fn chapter_gate_request_and_discovery_are_serialized() {
        use std::sync::atomic::AtomicBool;
        let state = super::PlaybackState::new();
        let (mut producer, mut consumer) = reader_audio::pcm_ring(8);
        producer.push(&[1., 2., 3., 4.]);
        state.request_chapter_gate(2).unwrap();
        assert!(state.record_chapter_boundary(2, 2, &AtomicBool::new(true), &AtomicBool::new(false)));
        let mut output = [9.; 4];
        assert_eq!(state.chapter_gate.try_render(&mut consumer, &mut output), Some((0, 2)));
        assert_eq!(output, [1., 2., 0., 0.]);
        state.release_chapter_gate().unwrap();
        assert_eq!(state.chapter_gate.try_render(&mut consumer, &mut output), Some((2, 2)));
        assert_eq!(output, [3., 4., 0., 0.]);
        let error = state.request_chapter_gate(2).expect_err("a late request must not claim an already submitted boundary");
        assert!(error.contains("seek back"), "late request should explain how to recover: {error}");
    }
    #[test]
    fn chapter_gate_can_be_armed_after_discovery_or_cancelled_before_it() {
        use std::sync::atomic::AtomicBool;
        let alive = AtomicBool::new(true);
        let failed = AtomicBool::new(false);
        let state = super::PlaybackState::new();
        assert!(state.record_chapter_boundary(1, 2, &alive, &failed));
        state.request_chapter_gate(1).unwrap();
        let (mut producer, mut consumer) = reader_audio::pcm_ring(8);
        producer.push(&[1., 2., 3.]);
        let mut output = [9.; 3];
        assert_eq!(state.chapter_gate.try_render(&mut consumer, &mut output), Some((0, 2)));
        state.release_chapter_gate().unwrap();
        assert_eq!(state.chapter_gate.try_render(&mut consumer, &mut output), Some((2, 1)));

        state.request_chapter_gate(2).unwrap();
        state.release_chapter_gate().unwrap();
        assert!(state.record_chapter_boundary(2, 3, &alive, &failed));
        producer.push(&[4.]);
        assert_eq!(state.chapter_gate.try_render(&mut consumer, &mut output), Some((3, 1)));
        assert_eq!(output, [4., 0., 0.]);
    }
    #[test]
    fn visibility_resume_only_applies_to_its_own_pause() {
        use std::sync::atomic::Ordering;
        let state = super::PlaybackState::new();
        let hidden = state.pause_for_visibility().unwrap();
        assert!(state.paused.load(Ordering::Acquire));
        assert!(state.pause_for_visibility().is_none());
        assert!(state.resume_after_visibility(hidden));
        assert!(!state.paused.load(Ordering::Acquire));

        let hidden = state.pause_for_visibility().unwrap();
        state.set_paused(true);
        assert!(!state.resume_after_visibility(hidden));
        assert!(state.paused.load(Ordering::Acquire));
    }

    #[test]
    fn chapter_pause_waits_for_device_timestamp_and_respects_cancellation() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let state = super::PlaybackState::new();
        state.request_chapter_gate(0).unwrap();
        assert!(state.record_chapter_boundary(0, 8, &AtomicBool::new(true), &AtomicBool::new(false)));
        assert!(!state.pause_at_presented_chapter_boundary(7, 100, 200, 0));
        assert!(!state.pause_at_presented_chapter_boundary(8, 0, 200, 0));
        assert!(!state.pause_at_presented_chapter_boundary(8, 100, 99, 0));
        assert!(!state.pause_at_presented_chapter_boundary(8, 100, 150, 200));
        assert!(state.pause_at_presented_chapter_boundary(8, 100, 200, 200));
        assert!(state.paused.load(Ordering::Acquire));
        state.set_paused(false);
        assert!(!state.pause_at_presented_chapter_boundary(8, 100, 201, 200));
        state.release_chapter_gate().unwrap();
        assert!(!state.pause_at_presented_chapter_boundary(8, 100, 202, 200));
    }
    #[test]
    fn cancelling_pending_chapter_pause_preserves_later_or_applied_transport_changes() {
        use std::sync::atomic::{AtomicBool, Ordering};
        fn armed() -> super::PlaybackState {
            let state = super::PlaybackState::new();
            state.request_chapter_gate(0).unwrap();
            assert!(state.record_chapter_boundary(0, 8, &AtomicBool::new(true), &AtomicBool::new(false)));
            assert!(state.pause_at_presented_chapter_boundary(8, 100, 100, 0));
            state
        }
        let pending = armed();
        pending.release_chapter_gate().unwrap();
        assert!(!pending.paused.load(Ordering::Acquire), "unapplied timer pause must be retracted");

        let changed = armed();
        changed.set_paused(true); // A later user transport action owns this revision.
        changed.release_chapter_gate().unwrap();
        assert!(changed.paused.load(Ordering::Acquire), "later user pause must survive cancellation");

        let applied = armed();
        applied.output_paused.store(true, Ordering::Release);
        applied.release_chapter_gate().unwrap();
        assert!(applied.paused.load(Ordering::Acquire), "an already applied pause must survive cancellation");
    }
    #[test]
    fn cancel_returns_busy_when_transport_state_is_locked() {
        use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};
        use std::time::Duration;
        let state = Arc::new(super::PlaybackState::new());
        state.request_chapter_gate(0).unwrap();
        assert!(state.record_chapter_boundary(0, 8, &AtomicBool::new(true), &AtomicBool::new(false)));
        assert!(state.pause_at_presented_chapter_boundary(8, 100, 100, 0));
        let transport = state.transport_lock.lock().unwrap();
        let cancel_state = state.clone();
        let (done, received) = mpsc::channel();
        let cancel = std::thread::spawn(move || { done.send(cancel_state.release_chapter_gate()).unwrap(); });
        assert!(received.recv_timeout(Duration::from_secs(1)).unwrap().is_err());
        cancel.join().unwrap();
        // An independently applied pause must survive the later retry.
        state.output_paused.store(true, Ordering::Release);
        drop(transport);
        state.release_chapter_gate().unwrap();
        assert!(state.paused.load(Ordering::Acquire));
    }
    #[test]
    fn cancellation_remains_responsive_while_device_pause_is_in_flight() {
        use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};
        use std::time::Duration;
        let state = Arc::new(super::PlaybackState::new());
        state.request_chapter_gate(0).unwrap();
        assert!(state.record_chapter_boundary(0, 8, &AtomicBool::new(true), &AtomicBool::new(false)));
        assert!(state.pause_at_presented_chapter_boundary(8, 100, 100, 0));
        let (started, begin) = mpsc::channel();
        let (finish, waiting) = mpsc::channel();
        let worker_state = state.clone();
        let device = std::thread::spawn(move || {
            started.send(()).unwrap();
            waiting.recv().unwrap(); // Simulate a slow platform pause call.
            worker_state.output_paused.store(true, Ordering::Release);
        });
        begin.recv_timeout(Duration::from_secs(1)).unwrap();
        state.release_chapter_gate().unwrap();
        assert!(!state.paused.load(Ordering::Acquire));
        finish.send(()).unwrap();
        device.join().unwrap();
        // The worker sees this desired/applied mismatch and resumes output on
        // its next pass; the cancellation is not overwritten by the ack.
        assert_ne!(state.paused.load(Ordering::Acquire), state.output_paused.load(Ordering::Acquire));
    }
    #[test]
    fn desktop_timing_validation_rejects_backward_and_split_grapheme_marks() {
        use reader_tts::leokani::WordTiming;
        let sentence = "one e\u{301} two";
        let mut prior = 0;
        let pcm = [0.; 20];
        assert!(super::validated_model_words(sentence, &pcm, &mut prior, vec![WordTiming { source_bytes: 0..3, samples: 0..10 }], false).is_some());
        assert_eq!(prior, 3);
        assert!(super::validated_model_words(sentence, &pcm, &mut prior, vec![WordTiming { source_bytes: 0..3, samples: 0..10 }], false).is_none());
        assert_eq!(prior, 3);
        assert!(super::validated_model_words(sentence, &pcm, &mut prior, vec![WordTiming { source_bytes: 4..5, samples: 0..10 }], false).is_none());
        assert!(super::validated_model_words(sentence, &pcm, &mut prior, vec![WordTiming { source_bytes: 4..7, samples: 0..21 }], false).is_none());
        assert!(super::validated_model_words(sentence, &pcm, &mut prior, vec![WordTiming { source_bytes: 4..7, samples: 0..20 }], false).is_some());
    }
    #[test]
    fn desktop_leokani_uses_the_terminal_rule_only_on_complete_tails() {
        use reader_tts::leokani::WordTiming;
        let mut pcm = vec![0.; 24_000];
        pcm[..14_400].fill(0.25);
        let words = vec![WordTiming { source_bytes: 0..3, samples: 0..4_800 },
            WordTiming { source_bytes: 4..7, samples: 4_800..21_600 }];
        let stationary = super::validated_model_words("one two", &pcm, &mut 0, words.clone(), false).unwrap();
        let complete = super::validated_model_words("one two", &pcm, &mut 0, words, true).unwrap();
        assert_eq!(stationary, [(0..3, 0. ..0.2), (4..7, 0.2..0.9)]);
        assert_eq!(complete, [(0..3, 0. ..0.2), (4..7, 0.2..0.72)]);
    }
    #[test]
    fn desktop_alignment_validation_rejects_nonfinite_and_overlapping_times() {
        use reader_align::DisplayWordAlignment as W;
        let word = |source, start_seconds, end_seconds| W { source, start_seconds, end_seconds };
        assert!(super::validated_alignment_words("one two", 24000, vec![word(0..3, 0., 0.5), word(4..7, 0.5, 1.)]).is_some());
        assert!(super::validated_alignment_words("one two", 24000, vec![word(0..3, f64::NAN, 0.5)]).is_none());
        assert!(super::validated_alignment_words("one two", 24000, vec![word(0..3, 0., 0.7), word(4..7, 0.6, 1.)]).is_none());
        assert!(super::validated_alignment_words("one two", 24000, vec![word(0..3, 0., 1.5)]).is_none());
    }
    use super::*;

    #[test]
    fn app_volume_is_bounded_and_gain_transitions_without_overshoot() {
        let state = PlaybackState::new();
        assert_eq!(state.volume_percent.load(Ordering::Relaxed), 100);
        state.set_volume(150);
        assert_eq!(state.volume_percent.load(Ordering::Relaxed), 100);
        state.set_volume(0);
        assert_eq!(state.volume_percent.load(Ordering::Relaxed), 0);
        let mut gain = 1.;
        for expected in [0.75, 0.5, 0.25, 0., 0.] {
            gain = advance_gain(gain, 0., 0.25);
            assert_eq!(gain, expected);
        }
        for expected in [0.25, 0.5, 0.5] {
            gain = advance_gain(gain, 0.5, 0.25);
            assert_eq!(gain, expected);
        }
        let mut output = [0f32; 8];
        let mut gain = 1.;
        write_scaled(&mut output, 2, &[0.8; 4], 0., 0.25, &mut gain);
        assert_eq!(output, [0.6, 0.6, 0.4, 0.4, 0.2, 0.2, 0., 0.]);
        write_scaled(&mut output, 2, &[0.8; 4], 0., 0.25, &mut gain);
        assert_eq!(output, [0.; 8]);
    }

    #[test]
    fn error_checkpoint_requires_drained_output_and_a_complete_last_sentence() {
        let state = PlaybackState::new();
        *state.unpronounceable_sentence.lock().unwrap() = Some((1, 0));
        state.timeline.lock().unwrap().push(Sentence { chapter: 0, index: 3, start: 0, sentence_start: 0,
            end: 100, words: vec![], warning: None });
        assert_eq!(state.drained_unpronounceable_sentence(), None);
        state.output_drained.store(true, Ordering::Release);
        assert_eq!(state.drained_unpronounceable_sentence(), None);
        state.mark_sentence_complete((0, 3), false);
        assert_eq!(state.drained_unpronounceable_sentence(), Some((1, 0)));
        *state.unpronounceable_sentence.lock().unwrap() = None;
        assert_eq!(state.drained_unpronounceable_sentence(), None);
    }

    #[test]
    fn completed_sentence_snapshot_excludes_partial_and_prunes_old_entries() {
        let state = PlaybackState::new();
        let mut timeline = state.timeline.lock().unwrap();
        for (chapter, index, start) in [(1, 3, 0), (1, 3, 100), (0, 2, 200)] {
            timeline.push(Sentence { chapter, index, start, sentence_start: start, end: start + 100, words: vec![], warning: None });
        }
        drop(timeline);
        state.mark_partial_submission((1, 3));
        let partial = state.output_queue_snapshot().unwrap();
        assert_eq!(partial.partial, Some((1, 3)));
        assert!(partial.complete.is_empty());
        state.mark_sentence_complete((1, 3), false);
        let completed = state.output_queue_snapshot().unwrap();
        assert_eq!(completed.partial, None);
        assert_eq!(completed.complete, [((1, 3), false)]);
        state.timeline.lock().unwrap().retain(|entry| entry.chapter == 0);
        state.mark_sentence_complete((0, 2), true);
        assert_eq!(state.completed_sentences(), Some(vec![((0, 2), true)]));
        let guard = state.output_sentences.lock().unwrap();
        assert_eq!(state.completed_sentences(), None);
        drop(guard);
    }
    #[test]
    fn played_history_needs_a_sealed_sentence_and_a_confirmed_end() {
        let state = PlaybackState::new();
        state.sample_rate.store(48_000, Ordering::Release);
        state.register_sentence_end((0, 4), 100);
        state.record_played_through(99);
        assert_eq!(state.last_completed_boundary(), None);
        assert_eq!(state.played_history().unwrap().tts_count(0, 0..8, None, []), 0);
        state.record_played_through(100);
        assert_eq!(state.last_completed_boundary(), Some(((0, 4), 100, 48_000)));
        assert_eq!(state.played_history().unwrap().tts_count(0, 0..8, None, []), 1);
        state.record_played_through(250);
        assert_eq!(state.played_history().unwrap().tts_count(0, 0..8, None, []), 1);
        // The end marker can arrive after the device has finished the last frame.
        state.register_sentence_end((0, 5), 200);
        state.record_played_through(130);
        assert_eq!(state.last_completed_boundary(), Some(((0, 5), 200, 48_000)));
        assert_eq!(state.played_history().unwrap().tts_count(0, 0..8, None, []), 2);
    }
    #[test]
    fn presented_word_reports_its_timing_source_only_inside_its_interval() {
        let state = PlaybackState::new();
        *state.timeline.lock().unwrap() = vec![Sentence { chapter: 0, index: 0, start: 0,
            sentence_start: 0, end: 50, warning: None, words: vec![
                Word { source: 0..3, start: 2, end: 10, asr_aligned: false },
                Word { source: 4..8, start: 20, end: 30, asr_aligned: true },
            ] }];
        state.record_presented(Some(5));
        let first = state.snapshot().0.unwrap();
        assert_eq!(first.word, Some(0..3)); assert!(!first.word_asr_aligned);
        state.record_presented(Some(15));
        let gap = state.snapshot().0.unwrap();
        assert_eq!(gap.word, None); assert!(!gap.word_asr_aligned);
        state.record_presented(Some(25));
        let second = state.snapshot().0.unwrap();
        assert_eq!(second.word, Some(4..8)); assert!(second.word_asr_aligned);
    }
    #[test]
    fn preparing_indicator_clears_on_scope_exit_without_clobbering_newer_work() {
        let state = PlaybackState::new();
        {
            let first = PreparingSentence::new(&state, (0, 1));
            assert_eq!(state.preparing_sentence(), Some(Some((0, 1))));
            let second = PreparingSentence::new(&state, (0, 2));
            drop(first);
            assert_eq!(state.preparing_sentence(), Some(Some((0, 2))));
            drop(second);
        }
        assert_eq!(state.preparing_sentence(), Some(None));
    }

    #[test]
    fn output_watchdog_only_times_unpaused_pending_audio_without_progress() {
        let mut watch = OutputStallWatchdog::default();
        let secs = Duration::from_secs;
        // Slow model inference before any audio is queued is not a stall.
        assert!(!watch.stalled(secs(0), false, false, 0, 0));
        assert!(!watch.stalled(secs(500), false, false, 0, 0));
        // A full ring with no consumer eventually fails, including when only
        // part of a sentence was queued.
        assert!(!watch.stalled(secs(501), true, false, 0, 0));
        assert!(!watch.stalled(secs(620), true, false, 0, 0));
        assert!(watch.stalled(secs(621), true, false, 0, 0));
        // Callback progress resets the window.
        assert!(!watch.stalled(secs(622), true, false, 0, 128));
        assert!(!watch.stalled(secs(741), true, false, 0, 128));
        // A pause longer than the timeout, and a quick pause/resume between
        // observations, both reset the window.
        assert!(!watch.stalled(secs(742), true, true, 1, 128));
        assert!(!watch.stalled(secs(1000), true, true, 1, 128));
        assert!(!watch.stalled(secs(1001), true, false, 2, 128));
        assert!(!watch.stalled(secs(1002), true, false, 2, 128));
        assert!(!watch.stalled(secs(1120), true, false, 2, 128));
        assert!(!watch.stalled(secs(1121), true, false, 4, 128));
        assert!(!watch.stalled(secs(1122), true, false, 4, 128));
        assert!(!watch.stalled(secs(1241), true, false, 4, 128));
        assert!(watch.stalled(secs(1242), true, false, 4, 128));
    }

    #[test]
    fn output_watchdog_detects_a_full_ring_without_a_consumer_and_resets_on_progress() {
        let (mut producer, mut consumer) = pcm_ring(4);
        let clock = Clock::new();
        let mut watch = OutputStallWatchdog::default();
        assert_eq!(producer.push(&[0.1; 8]), 4);
        assert_eq!(producer.push(&[0.1; 4]), 0);
        let pending = waiting_for_output(4, clock.consumed.load(Ordering::Acquire), false, 0, 0, 0);
        assert!(pending);
        assert!(!watch.stalled(Duration::ZERO, pending, false, 0, 0));
        assert!(watch.stalled(OUTPUT_STALL_TIMEOUT, pending, false, 0, 0));
        let mut pcm = [0.; 2];
        let read = consumer.render(&mut pcm);
        clock.record(1, 0, read as u64, 24_000);
        let consumed = clock.consumed.load(Ordering::Acquire);
        assert_eq!(consumed, 2);
        assert!(!watch.stalled(OUTPUT_STALL_TIMEOUT, waiting_for_output(4, consumed, false, 0, 0, 0), false, 0, consumed));
        assert!(!waiting_for_output(4, 4, false, 0, 0, 0));
        assert!(waiting_for_output(4, 4, true, 500, 499, 0));
        assert!(!waiting_for_output(4, 4, true, 500, 500, 0));
    }

    #[test]
    fn preparation_wait_requires_a_recent_input_shortfall_and_an_expired_horizon() {
        let delay = crate::playback_status::PREPARATION_WAIT_DELAY.as_nanos() as u64;
        let end = 1_000_000_000;
        let now = end + delay;
        assert!(!waiting_for_preparation(0, 0, false, 0, now, 0));
        assert!(!waiting_for_preparation(10, NO_FRAME, false, end, now, 0));
        assert!(!waiting_for_preparation(10, 9, false, end, now, 0));
        assert!(!waiting_for_preparation(10, 10, false, end, now - 1, 0));
        assert!(waiting_for_preparation(10, 10, false, end, now, 0));
        assert!(!waiting_for_preparation(10, 10, true, end, now, 0));
        assert!(!waiting_for_preparation(10, 10, false, end, now, now));
        assert!(waiting_for_preparation(10, 10, false, end, now + delay, now));
    }

    #[test]
    fn each_voice_rejects_incompatible_model_sample_rates() {
        for choice in VoiceChoice::ALL {
            assert!(validate_voice_rate(choice, 24_000).is_ok());
            for rate in [0, 16_000, 22_050, 44_100, 48_000] {
                let error = validate_voice_rate(choice, rate).unwrap_err();
                assert!(error.contains(choice.name()));
                assert!(error.contains(&rate.to_string()));
                assert!(error.contains("24000 Hz"));
            }
        }
    }

    #[test]
    fn voice_selection_uses_explicit_choice_and_reports_missing_model() {
        assert_eq!(VoiceChoice::from_setting(None), Ok(VoiceChoice::Phonon));
        assert_eq!(VoiceChoice::from_setting(Some("leokani")), Ok(VoiceChoice::Leokani));
        assert!(VoiceChoice::from_setting(Some("unknown")).is_err());
        assert_eq!(VoiceChoice::from_setting(Some("sky")), Ok(VoiceChoice::Sky));
        let missing = std::env::temp_dir().join(format!("narrator-missing-voice-{}", std::process::id()));
        let error = match load_voice(VoiceChoice::Phonon, &missing, |_| {}) {
            Err(error) => error,
            Ok(_) => panic!("missing model unexpectedly loaded"),
        };
        assert!(error.contains("NARRATOR_PHONON_MODEL"));
    }
    #[test]
    fn playback_gate_serializes_sessions_and_cancel_unblocks_waiter() {
        let gate = Arc::new(Mutex::new(()));
        let guard = gate.lock().unwrap();
        let alive = Arc::new(AtomicBool::new(true));
        let waiting_gate = gate.clone();
        let waiting_alive = alive.clone();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let got = acquire_playback(&waiting_gate, &waiting_alive)
                .unwrap()
                .is_some();
            done_tx.send(got).unwrap();
        });
        assert!(done_rx.recv_timeout(Duration::from_millis(30)).is_err());
        alive.store(false, Ordering::Release);
        assert!(!done_rx.recv_timeout(Duration::from_secs(1)).unwrap());
        thread.join().unwrap();
        drop(guard);
        assert!(acquire_playback(&gate, &AtomicBool::new(true))
            .unwrap()
            .is_some());
    }
    #[test]
    #[ignore = "requires Paradee, mesm-tts, ONNX Runtime and explicit null output"]
    fn voices_that_time_their_own_words_run_through_native_output_without_an_aligner() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        for voice in [VoiceChoice::MESM, VoiceChoice::PARADEE] {
            let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
            book.chapters.truncate(1);
            book.chapters[0].sentences.truncate(2);
            let sentences: Vec<String> = book.chapters[0].sentences.iter().map(|sentence| sentence.text.clone()).collect();
            let state = Arc::new(PlaybackState::new());
            let result = stream_audio(PathBuf::from("/unused-phonon-model"), voice, Arc::new(book), 0, 0,
                Arc::new(AtomicBool::new(true)), state.clone());
            assert!(result.is_ok(), "{voice:?}: {result:?}");
            assert_eq!(state.completed_sentences().unwrap().len(), 2, "{voice:?}");
            let timeline = state.timeline.lock().unwrap();
            assert!(timeline.iter().all(|segment| segment.warning.is_none()), "{voice:?}");
            for (index, text) in sentences.iter().enumerate() {
                let words: usize = timeline.iter().filter(|segment| segment.index == index).map(|segment| segment.words.len()).sum();
                assert!(words > 0 && words >= text.split_whitespace().count(), "{voice:?} timed {words} words of {text:?}");
            }
        }
    }

    #[test]
    #[ignore = "requires Sky, eSpeak, ONNX Runtime, alignment model and explicit null output"]
    fn sky_runs_through_native_output_with_word_alignment() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(3);
        let state = Arc::new(PlaybackState::new());
        let result = stream_audio(PathBuf::from("/unused"), VoiceChoice::Sky, Arc::new(book), 0, 2,
            Arc::new(AtomicBool::new(true)), state.clone());
        assert!(result.is_ok(), "Sky native output failed: {result:?}");
        assert!(state.callback_consumed.load(Ordering::Acquire) > 0, "no audio consumed");
        assert!(state.completed_sentences().unwrap().iter().any(|(_, aligned)| *aligned),
            "Sky did not expose aligned words: warnings={:?}", state.snapshot().1);
    }
    #[test]
    #[ignore = "requires a Phonon model and explicitly configured null audio output"]
    fn phonon_runs_through_native_output_on_explicit_test_device() {
        assert_eq!(
            std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(),
            Ok("1")
        );
        let path = PathBuf::from(std::env::var_os("NARRATOR_PHONON_MODEL").expect("model path"));
        let mut book =
            reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
                .unwrap();
        book.chapters.truncate(1);
        // The heading contains a digit that this aligner cannot normalize;
        // exercise an ordinary spoken sentence instead.
        book.chapters[0].sentences.truncate(3);
        let state = Arc::new(PlaybackState::new());
        let alive = Arc::new(AtomicBool::new(true));
        let result = stream_audio(path, VoiceChoice::Phonon, Arc::new(book), 0, 2, alive, state.clone());
        assert!(result.is_ok(), "native test output failed: {result:?}");
        assert!(state.completed_sentences().unwrap().iter().any(|(_, asr)| *asr),
            "Phonon output did not expose successful ASR alignment: completion={:?}, warnings={:?}, segments={:?}",
            state.completed_sentences(), state.snapshot().1,
            state.timeline.lock().unwrap().iter().map(|segment| (segment.chapter, segment.index, segment.words.len(), segment.warning.clone())).collect::<Vec<_>>());
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak, ONNX Runtime and explicitly configured null output"]
    fn unpronounceable_sentence_records_recovery_identity_after_prior_audio() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(2);
        book.chapters[0].sentences[0].text = "The lighthouse shines brightly.".into();
        book.chapters[0].sentences[1].text = "\u{e000}\u{e001}".into();
        let state = Arc::new(PlaybackState::new());
        let result = stream_audio(PathBuf::from("/unused"), VoiceChoice::Leokani, Arc::new(book), 0, 0,
            Arc::new(AtomicBool::new(true)), state.clone());
        assert!(matches!(&result, Err(error) if error == "no pronounceable text"), "unexpected result: {result:?}");
        assert_eq!(state.unpronounceable_sentence(), Some((0, 1)));
        assert_eq!(state.drained_unpronounceable_sentence(), Some((0, 1)));
        assert!(state.callback_consumed.load(Ordering::Acquire) > 0, "preceding audio was not consumed");
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak NG, ONNX Runtime and explicitly configured null output"]
    fn leokani_runs_through_native_output_on_explicit_test_device() {
        assert_eq!(
            std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(),
            Ok("1")
        );
        assert_eq!(
            std::env::var("NARRATOR_TTS_VOICE").as_deref(),
            Ok("leokani")
        );
        let mut book =
            reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
                .unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(2);
        let state = Arc::new(PlaybackState::new());
        let result = stream_audio(
            PathBuf::from("/unused-phonon-model"),
            VoiceChoice::Leokani,
            Arc::new(book),
            0,
            0,
            Arc::new(AtomicBool::new(true)),
            state.clone(),
        );
        assert!(
            result.is_ok(),
            "native Leokani test output failed: {result:?}"
        );
        assert!(state.completed_sentences().unwrap().iter().all(|(_, asr)| !asr),
            "model-provided timings must not be labeled ASR alignment");
        let timeline = state.timeline.lock().unwrap();
        assert!(
            timeline.iter().any(|sentence| !sentence.words.is_empty()),
            "test fixture did not produce mapped words"
        );
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak, ONNX Runtime and explicitly configured null output"]
    fn native_output_records_chapter_transition_at_next_chapter_start() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(2);
        let mut second: reader_epub::Chapter = serde_json::from_value(
            serde_json::to_value(&book.chapters[0]).unwrap()).unwrap();
        second.linear = true;
        book.chapters.push(second);
        let expected: Vec<_> = (0..2).map(|chapter| {
            reader_epub::speech_cursor::SpeechCursor::new(&book, chapter, 0)
                .take_while(|item| item.chapter == chapter).count()
        }).collect();
        let state = Arc::new(PlaybackState::new());
        let result = stream_audio(PathBuf::from("/unused-phonon-model"), VoiceChoice::Leokani,
            Arc::new(book), 0, 0, Arc::new(AtomicBool::new(true)), state.clone());
        assert!(result.is_ok(), "native output failed: {result:?}");
        let timeline = state.timeline.lock().unwrap();
        let first_next = timeline.iter().find(|segment| segment.chapter == 1).expect("next chapter audio");
        let last_prior = timeline.iter().filter(|segment| segment.chapter == 0).last().expect("previous chapter audio");
        assert_eq!(last_prior.end, first_next.start);
        assert_eq!(state.chapter_boundaries.lock().unwrap().boundaries.get(&0), Some(&first_next.start));
        let final_end = timeline.iter().filter(|segment| segment.chapter == 1).last().unwrap().end;
        assert_eq!(state.chapter_boundaries.lock().unwrap().boundaries.get(&1), Some(&final_end));
        let history = state.preparation_history().unwrap();
        assert_eq!(history.counts(0, 0, 2), (expected[0], 0));
        assert_eq!(history.counts(1, 0, 2), (expected[1], 0));
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak, ONNX Runtime and pause-capable output"]
    fn pending_chapter_gate_holds_and_releases_real_pipeline_output() {
        exercise_chapter_gate(false);
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak, ONNX Runtime and pause-capable output"]
    fn final_chapter_gate_pauses_then_finishes_after_resume() {
        exercise_chapter_gate(true);
    }
    fn exercise_chapter_gate(final_chapter: bool) {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(2);
        let mut second: reader_epub::Chapter = serde_json::from_value(
            serde_json::to_value(&book.chapters[0]).unwrap()).unwrap();
        second.linear = true;
        if !final_chapter { book.chapters.push(second); }
        let state = Arc::new(PlaybackState::new());
        state.set_volume(0);
        state.set_speed(75);
        state.request_chapter_gate(0).unwrap();
        let alive = Arc::new(AtomicBool::new(true));
        let worker_state = state.clone();
        let worker_alive = alive.clone();
        let worker = std::thread::spawn(move || stream_audio(PathBuf::from("/unused-phonon-model"),
            VoiceChoice::Leokani, Arc::new(book), 0, 0, worker_alive, worker_state));
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut held = None;
        while Instant::now() < deadline && !worker.is_finished() {
            let boundary = state.chapter_boundaries.lock().unwrap().boundaries.get(&0).copied();
            if let Some(boundary) = boundary {
                if state.callback_consumed.load(Ordering::Acquire) >= boundary
                    && state.output_paused.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(100));
                    held = Some((boundary, state.callback_consumed.load(Ordering::Acquire)));
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let release_deadline = Instant::now() + Duration::from_secs(2);
        let released = loop {
            if state.release_chapter_gate().is_ok() { break true; }
            if Instant::now() >= release_deadline { break false; }
            std::thread::sleep(Duration::from_millis(1));
        };
        if released && held.is_some() {
            state.set_speed(200);
            state.set_paused(false);
        }
        if held.is_none() || !released { alive.store(false, Ordering::Release); }
        let result = worker.join().unwrap();
        let (boundary, consumed) = held.unwrap_or_else(|| panic!("did not observe an applied boundary pause: {result:?}"));
        assert!(released, "could not release chapter gate");
        assert_eq!(consumed, boundary, "next chapter crossed an armed gate");
        assert!(result.is_ok(), "output failed after release: {result:?}");
        if final_chapter {
            assert_eq!(state.callback_consumed.load(Ordering::Acquire), boundary);
        } else {
            assert!(state.callback_consumed.load(Ordering::Acquire) > boundary, "release did not resume output");
        }
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak, ONNX Runtime and explicitly configured null output"]
    fn leokani_generation_presets_produce_timed_audio_at_different_rates() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(2);
        let book = Arc::new(book);
        let mut durations = Vec::new();
        for speed in [90, 150] {
            let state = Arc::new(PlaybackState::new());
            stream_audio_at_speed(PathBuf::from("/unused"), VoiceChoice::Leokani, book.clone(), 0, 0,
                Arc::new(AtomicBool::new(true)), state.clone(), speed).unwrap();
            let timeline = state.timeline.lock().unwrap();
            assert!(timeline.iter().any(|sentence| !sentence.words.is_empty()), "no word timings at {speed}%");
            assert!(timeline.iter().all(|sentence| sentence.words.iter().all(|word|
                sentence.start <= word.start && word.start < word.end && word.end <= sentence.end)));
            durations.push(timeline.iter().map(|sentence| sentence.end - sentence.start).sum::<u64>());
        }
        assert!(durations[1] < durations[0], "faster generation should shorten audio: {durations:?}");
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak, ONNX Runtime and explicitly configured null output"]
    fn playback_rate_scales_real_model_audio_and_word_timeline() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(2);
        let book = Arc::new(book);
        let mut lengths = Vec::new();
        let mut output_frames = Vec::new();
        for percent in [100, 200] {
            let state = Arc::new(PlaybackState::new());
            stream_audio_with_timing(PathBuf::from("/unused"), VoiceChoice::Leokani, book.clone(), 0, 0,
                Arc::new(AtomicBool::new(true)), state.clone(), 100, true, percent, None).unwrap();
            let timeline = state.timeline.lock().unwrap();
            assert!(timeline.iter().any(|sentence| !sentence.words.is_empty()));
            assert!(timeline.iter().all(|sentence| sentence.words.iter().all(|word|
                sentence.start <= word.start && word.start < word.end && word.end <= sentence.end)));
            lengths.push(timeline.iter().map(|sentence| sentence.end - sentence.start).sum::<u64>());
            output_frames.push(state.callback_output_frames.load(Ordering::Acquire));
        }
        assert_eq!(lengths[0], lengths[1], "rate must not move word or sentence boundaries");
        assert!((output_frames[0] as i64 - 2 * output_frames[1] as i64).abs() <= 1, "{output_frames:?}");
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak, ONNX Runtime and explicitly configured null output"]
    fn paused_session_does_not_present_audio_until_resumed() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(3);
        let state = Arc::new(PlaybackState::new());
        state.set_paused(true);
        let active = Arc::new(AtomicBool::new(true));
        let worker_state = state.clone();
        let worker_active = active.clone();
        let worker = std::thread::spawn(move || stream_audio(PathBuf::from("/unused"), VoiceChoice::Leokani,
            Arc::new(book), 0, 2, worker_active, worker_state));
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline && !worker.is_finished()
            && state.timeline.lock().is_ok_and(|timeline| timeline.is_empty()) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let prepared = state.timeline.lock().is_ok_and(|timeline| !timeline.is_empty());
        std::thread::sleep(Duration::from_millis(250));
        let silent = state.frame.load(Ordering::Acquire) == NO_FRAME
            && state.max_presented.load(Ordering::Acquire) == 0
            && state.callback_consumed.load(Ordering::Acquire) == 0;
        state.set_paused(false);
        let result = worker.join().unwrap();
        assert!(prepared, "sentence did not begin preparing while paused: {result:?}");
        assert!(silent, "paused session presented audio before resume");
        assert!(result.is_ok(), "resuming failed: {result:?}");
        assert!(state.callback_consumed.load(Ordering::Acquire) > 0, "resumed callback did not consume audio");
        assert!(state.max_presented.load(Ordering::Acquire) > 0, "resumed session did not present audio");
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak, ONNX Runtime and explicitly configured null output"]
    fn paused_output_can_prepare_ahead_and_cancel_without_presenting_audio() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        let chapter = &mut book.chapters[0];
        chapter.title.clear();
        chapter.sentences = (0..24).map(|index| reader_epub::Sentence {
            id: format!("s{index}"), chapter_id: chapter.id.clone(), text: "The lighthouse shines brightly.".into(),
            start_index: 0, end_index: 0, formatting: vec![], block_type: None,
            block_level: None, is_block_start: true, is_block_end: true, spoken: None,
        }).collect();
        let state = Arc::new(PlaybackState::new()); state.set_paused(true);
        let active = Arc::new(AtomicBool::new(true));
        let worker_state = state.clone(); let worker_active = active.clone();
        let (done, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let outcome = stream_audio(PathBuf::from("/unused"), VoiceChoice::Leokani, Arc::new(book), 0, 0, worker_active, worker_state);
            let _ = done.send(outcome);
        });
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline && state.prepared_sentences().is_none_or(|items| items.len() < 2) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let staged = state.prepared_sentences().unwrap_or_default();
        let silent = state.callback_consumed.load(Ordering::Acquire) == 0;
        active.store(false, Ordering::Release);
        let stopped = result.recv_timeout(Duration::from_secs(20));
        assert!(staged.len() >= 2, "expected multiple prepared sentences, got {staged:?}");
        assert!(silent, "paused prefetch presented audio");
        assert!(stopped.is_ok(), "cancel did not release the prefetch pipeline");
        assert!(state.chapter_boundaries.lock().unwrap().boundaries.get(&0).is_none(),
            "cancelled partial output must not publish an end-of-book boundary");
    }
    #[test]
    #[ignore = "requires pinned Leokani, eSpeak, ONNX Runtime and an explicit null audio output"]
    fn leokani_unsupported_phonemes_warn_on_the_presented_sentence() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(2);
        book.chapters[0].title.clear();
        book.chapters[0].sentences[0].text = "A العربية text appears.".into();
        book.chapters[0].sentences[1].text = "The lighthouse shines brightly.".into();
        let state = Arc::new(PlaybackState::new());
        let result = stream_audio(
            PathBuf::from("/unused-phonon-model"), VoiceChoice::Leokani,
            Arc::new(book), 0, 0, Arc::new(AtomicBool::new(true)), state.clone(),
        );
        assert!(result.is_ok(), "native Leokani test output failed: {result:?}");
        let timeline = state.timeline.lock().unwrap();
        let mixed = timeline.iter().find(|sentence| sentence.index == 0).expect("mixed sentence was queued");
        assert!(mixed.warning.as_deref().is_some_and(|warning| warning.contains("spoken as expected")));
        let plain = timeline.iter().find(|sentence| sentence.index == 1).expect("ordinary sentence was queued");
        assert!(!plain.warning.as_deref().is_some_and(|warning| warning.contains("spoken as expected")));
    }
    #[test]
    #[ignore = "requires pinned Leokani, eSpeak, ONNX Runtime and an explicit null audio output"]
    fn leokani_unsupported_phonemes_warn_on_every_long_sentence_chunk() {
        assert_eq!(std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(), Ok("1"));
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        book.chapters[0].title.clear();
        book.chapters[0].sentences[0].text = format!("{}A العربية text appears.", "lighthouse ".repeat(60));
        let text = &book.chapters[0].sentences[0].text;
        let Voice::Leokani { tts, frontend, .. } = load_voice(VoiceChoice::Leokani, Path::new("/unused"), |_| {}).unwrap()
        else { panic!("expected Leokani voice") };
        let phonemes = frontend.phonemize_with_provenance(text).unwrap().phonemes;
        assert!(tts.token_count(&phonemes) > 400 && tts.has_unsupported_phonemes(&phonemes));
        drop((tts, frontend));
        let state = Arc::new(PlaybackState::new());
        let result = stream_audio(
            PathBuf::from("/unused-phonon-model"), VoiceChoice::Leokani,
            Arc::new(book), 0, 0, Arc::new(AtomicBool::new(true)), state.clone(),
        );
        assert!(result.is_ok(), "native long Leokani test output failed: {result:?}");
        let timeline = state.timeline.lock().unwrap();
        assert!(timeline.len() > 1, "the test sentence was not chunked");
        assert!(timeline.iter().all(|sentence| sentence.warning.as_deref().is_some_and(|warning| warning.contains("spoken as expected"))));
    }
    #[test]
    #[ignore = "requires Leokani, eSpeak NG, ONNX Runtime and explicitly configured null output"]
    fn leokani_long_sentence_streams_multiple_chunks_on_explicit_test_device() {
        assert_eq!(
            std::env::var("NARRATOR_DESKTOP_NULL_SMOKE").as_deref(),
            Ok("1")
        );
        assert_eq!(
            std::env::var("NARRATOR_TTS_VOICE").as_deref(),
            Ok("leokani")
        );
        let mut book = reader_epub::parse_epub(include_bytes!(
            "../../../benchmarks/fixtures/leokani-long-alternating.epub"
        ))
        .unwrap();
        book.chapters.truncate(1);
        // Select the long passage even if the parser also exposes a title.
        let long_sentence = reader_epub::speech_cursor::SpeechCursor::new(&book, 0, 0)
            .max_by_key(|sentence| sentence.text.len())
            .expect("long fixture has a spoken sentence")
            .sentence;
        // Verify this exact frontend/model combination really needs chunks.
        // A previous repeated-letter fixture was shortened by eSpeak and did
        // not reach the model limit, leaving the chunk path untested.
        let text = &book.chapters[0].sentences[long_sentence].text;
        let Voice::Leokani { tts, frontend, mut contextual } =
            load_voice(VoiceChoice::Leokani, std::path::Path::new("/unused"), |_| {}).unwrap()
        else { panic!("expected Leokani voice") };
        let phonemes = contextual.as_mut().and_then(|g| g.phrase_words(text).ok())
            .map(|piece| piece.phonemes)
            .unwrap_or_else(|| frontend.phonemize_with_provenance(text).unwrap().phonemes);
        let tokens = tts.token_count(&phonemes);
        assert!(tokens > 400, "fixture only produced {tokens} tokens");
        drop((tts, frontend, contextual));
        book.chapters[0].sentences.truncate(long_sentence + 1);
        let state = Arc::new(PlaybackState::new());
        let result = stream_audio(
            PathBuf::from("/unused-phonon-model"),
            VoiceChoice::Leokani,
            Arc::new(book),
            0,
            long_sentence,
            Arc::new(AtomicBool::new(true)),
            state.clone(),
        );
        assert!(
            result.is_ok(),
            "native long Leokani output failed: {result:?}"
        );
        let timeline = state.timeline.lock().unwrap();
        assert!(
            timeline.len() > 1,
            "long sentence was not streamed in chunks: sentence {long_sentence}, timeline entries {}",
            timeline.len()
        );
        assert!(timeline.iter().all(|segment| segment.index == long_sentence));
        assert!(
            timeline.windows(2).all(|pair| pair[0].end == pair[1].start),
            "chunk timeline is discontinuous"
        );
    }
    #[test]
    fn clock_excludes_underrun_silence_and_preserves_content_position() {
        let clock = Clock::new();
        clock.record(1_000_000_000, 0, 480, 48_000);
        clock.record(1_020_000_000, 480, 480, 48_000);
        assert_eq!(clock.presented_after(1_005_000_000, 48_000, 0), Some(240));
        assert_eq!(clock.presented_after(1_015_000_000, 48_000, 0), None);
        assert_eq!(clock.sample_after(1_015_000_000, 48_000, 0), (None, Some(480)));
        assert_eq!(clock.presented_after(1_025_000_000, 48_000, 0), Some(720));
    }
    #[test]
    fn resume_rejects_pre_pause_timestamps_until_a_new_callback() {
        let clock = Clock::new();
        clock.record(1_000_000_000, 0, 480, 48_000);
        let watermark = clock.written.load(Ordering::SeqCst);
        assert_eq!(
            clock.presented_after(1_005_000_000, 48_000, watermark),
            None
        );
        clock.record(4_000_000_000, 480, 480, 48_000);
        assert_eq!(
            clock.presented_after(4_005_000_000, 48_000, watermark),
            Some(720)
        );
    }
    #[test]
    fn timeline_changes_chapter_at_the_presented_frame() {
        let state = PlaybackState::new();
        *state.timeline.lock().unwrap() = vec![
            Sentence {
                chapter: 0,
                index: 3,
                start: 0,
                sentence_start: 0,
                end: 10,
                words: vec![],
                warning: None,
            },
            Sentence {
                chapter: 1,
                index: 0,
                start: 10,
                sentence_start: 10,
                end: 20,
                words: vec![],
                warning: None,
            },
        ];
        state.frame.store(9, Ordering::Release);
        assert_eq!(state.snapshot().0.unwrap().chapter, 0);
        state.frame.store(10, Ordering::Release);
        let next = state.snapshot().0.unwrap();
        assert_eq!((next.chapter, next.sentence), (1, 0));
    }

    #[test]
    fn presented_elapsed_stays_relative_to_sentence_across_chunks_and_pruning() {
        let state = PlaybackState::new();
        state.sample_rate.store(100, Ordering::Release);
        *state.timeline.lock().unwrap() = vec![
            Sentence { chapter: 0, index: 0, start: 0, sentence_start: 0, end: 100, words: vec![], warning: None },
            Sentence { chapter: 0, index: 0, start: 100, sentence_start: 0, end: 200, words: vec![], warning: None },
            Sentence { chapter: 0, index: 0, start: 200, sentence_start: 0, end: 300, words: vec![], warning: None },
            Sentence { chapter: 0, index: 0, start: 300, sentence_start: 0, end: 400, words: vec![], warning: None },
            Sentence { chapter: 0, index: 0, start: 400, sentence_start: 0, end: 500, words: vec![], warning: None },
        ];
        state.frame.store(450, Ordering::Release);
        let position = state.snapshot().0.unwrap();
        assert_eq!(position.elapsed_frames, 450);
        assert!(state.timeline.lock().unwrap().len() < 5);
        state.frame.store(470, Ordering::Release);
        assert_eq!(state.snapshot().0.unwrap().elapsed_frames, 470);
    }

    #[test]
    fn failure_checkpoint_survives_skipped_segments_and_rejects_future_boundaries() {
        let state = PlaybackState::new();
        *state.timeline.lock().unwrap() = vec![
            Sentence { chapter: 0, index: 0, start: 0, sentence_start: 0, end: 100, words: vec![], warning: None },
            Sentence { chapter: 0, index: 1, start: 100, sentence_start: 100, end: 120, words: vec![], warning: None },
            Sentence { chapter: 1, index: 0, start: 120, sentence_start: 120, end: 200, words: vec![], warning: None },
        ];
        assert_eq!(state.last_presented_sentence(), None);
        state.frame.store(0, Ordering::Release);
        assert_eq!(state.last_presented_sentence(), None);
        state.frame.store(90, Ordering::Release);
        assert_eq!(state.snapshot().0.unwrap().sentence, 0);
        // A poll can skip the complete middle sentence. At the exact next
        // boundary only the preceding sentence is confirmed to have begun.
        state.frame.store(120, Ordering::Release);
        assert_eq!(state.last_presented_sentence(), Some((0, 1)));
        state.record_presented(Some(121));
        assert_eq!(state.last_presented_sentence(), Some((1, 0)));
        // The audio monitor can observe a short sentence without the UI ever
        // polling it. Preserve that observation across a later missing sample.
        state.record_presented(None);
        assert_eq!(state.last_presented_sentence(), Some((1, 0)));
    }
    #[test]
    fn queued_alignment_warnings_follow_presented_audio() {
        let state = PlaybackState::new();
        *state.timeline.lock().unwrap() = vec![
            Sentence { chapter: 0, index: 0, start: 0, sentence_start: 0, end: 10, words: vec![], warning: None },
            Sentence { chapter: 0, index: 1, start: 10, sentence_start: 10, end: 20, words: vec![], warning: Some("unmapped".into()) },
            Sentence { chapter: 0, index: 2, start: 20, sentence_start: 20, end: 30, words: vec![], warning: None },
        ];
        assert_eq!(state.snapshot().2, None);
        state.frame.store(9, Ordering::Release);
        assert_eq!(state.snapshot().2, None);
        state.frame.store(10, Ordering::Release);
        assert_eq!(state.snapshot().2.as_deref(), Some("unmapped"));
        state.frame.store(20, Ordering::Release);
        assert_eq!(state.snapshot().2, None);
        state.warn("global".into());
        assert_eq!(state.snapshot().1.as_deref(), Some("global"));
    }
    #[test]
    fn timeline_prunes_only_old_entries_and_handles_clock_regression() {
        let state = PlaybackState::new();
        state.sample_rate.store(100, Ordering::Release);
        *state.timeline.lock().unwrap() = (0..8)
            .map(|index| Sentence {
                chapter: index / 3,
                index,
                start: index as u64 * 100,
                sentence_start: index as u64 * 100,
                end: (index as u64 + 1) * 100,
                words: vec![],
                warning: None,
            })
            .collect();
        state.frame.store(500, Ordering::Release);
        assert_eq!(state.snapshot().0.unwrap().sentence, 5);
        let remaining: Vec<_> = state
            .timeline
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.index)
            .collect();
        assert_eq!(remaining, vec![2, 3, 4, 5, 6, 7]);
        state.frame.store(100, Ordering::Release);
        assert!(state.snapshot().0.is_none());
        assert_eq!(state.timeline.lock().unwrap().len(), 6);
        state.frame.store(NO_FRAME, Ordering::Release);
        assert!(state.snapshot().0.is_none());
        assert_eq!(state.timeline.lock().unwrap().len(), 6);
    }
    #[test]
    fn resampling_preserves_duration_and_constant_signal() {
        let output = resample(&vec![0.5; 2400], 24_000, 48_000);
        assert_eq!(output.len(), 4800);
        assert!(output.iter().all(|x| (*x - 0.5).abs() < 1e-5));
    }
    #[test]
    fn word_positions_stay_on_the_source_clock_through_live_changes() {
        let word = source_word_frames(0.25..0.75, 1000, 49_000, 48_000).unwrap();
        assert_eq!(word, 13_000..37_000);
        let clock = Clock::new();
        clock.record(1_000_000_000, 12_520, 480, 48_000);
        clock.record_rate(1_010_000_000, crate::live_rate::Rendered {
            source_start: 13_000 * 4, source_end: 13_960 * 4, output_frames: 480, step: 8,
        }, 48_000);
        assert_eq!(clock.presented_after(1_009_000_000, 48_000, 0), Some(12_952));
        assert_eq!(clock.presented_after(1_010_000_000, 48_000, 0), Some(word.start));
        assert_eq!(clock.presented_after(1_015_000_000, 48_000, 0), Some(13_480));
        assert_eq!(clock.consumed.load(Ordering::Acquire), 13_960);
    }
}
