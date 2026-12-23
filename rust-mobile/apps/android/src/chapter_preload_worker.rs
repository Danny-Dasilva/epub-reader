//! Opt-in chapter preparation for the selected voice, including Auto.
//!
//! The voice lock is acquired for at most one sentence at a time. Playback
//! must cancel this worker before requesting its own lock. Leokani inference
//! can be terminated; other engines may need to finish an in-flight call.
//! Only bounded, validated cache entries are retained, including complete
//! long sentences produced by the chunked Leokani path.
use super::*;
#[path = "chapter_preload.rs"]
mod schedule;
#[path = "preload_activation.rs"]
mod activation;
#[path = "preload_foreground.rs"]
mod foreground;
#[path = "preload_generation.rs"]
mod generation;
#[path = "preload_retry.rs"]
mod retry;
#[path = "preload_exit.rs"]
mod exit;
#[cfg(narrator_fast_cached_start)]
#[path = "preload_retirement.rs"]
mod retirement;
#[cfg(feature = "reader-preload-alignment-handoff")]
#[path = "preload_handoff.rs"]
mod handoff;
#[cfg(feature = "experimental-long-preload-interrupt")]
#[path = "preload_long_start.rs"]
mod long_start;
#[cfg(feature = "reader-preload-alignment-handoff")]
pub use handoff::{retained_prefix, Wait as HandoffWait};
#[path = "preload_workers.rs"]
pub(crate) mod preload_workers;
use std::{sync::atomic::{AtomicUsize, Ordering}, time::Duration};

static FOREGROUND: OnceLock<foreground::ForegroundGate> = OnceLock::new();
fn foreground() -> &'static foreground::ForegroundGate { FOREGROUND.get_or_init(Default::default) }
pub fn is_foreground() -> bool { foreground().visible() }
pub fn set_foreground(visible: bool) {
    foreground().set_visible(visible);
    #[cfg(feature = "benchmark-sentence-cache")]
    log::info!("preload_visibility visible={visible}");
}

static WORKERS: OnceLock<Arc<preload_workers::Registry>> = OnceLock::new();
fn workers() -> &'static Arc<preload_workers::Registry> {
    WORKERS.get_or_init(|| Arc::new(preload_workers::Registry::default()))
}
pub fn reserve_installation() -> Option<preload_workers::Installation> { workers().installation() }
/// Invalidate an in-flight startup with the same admission fence as a handle.
pub fn cancel_start(alive: &AtomicBool) { crate::cache_admission::cancel(&SENTENCE_CACHE, alive); }

fn cache_outcome(result: crate::sentence_cache::RoomInsert) -> schedule::Outcome {
    match result {
        crate::sentence_cache::RoomInsert::Inserted => schedule::Outcome::Retained,
        crate::sentence_cache::RoomInsert::Saved => schedule::Outcome::Saved,
        crate::sentence_cache::RoomInsert::Full => schedule::Outcome::CacheFull,
        crate::sentence_cache::RoomInsert::Oversized { frames, rate } => schedule::Outcome::Oversized { frames, rate },
        crate::sentence_cache::RoomInsert::Stale => schedule::Outcome::Retry,
        crate::sentence_cache::RoomInsert::Invalid => schedule::Outcome::Unavailable,
    }
}

fn oversized_audio(pcm: &[f32], chunk: &[f32], rate: u32) -> schedule::Outcome {
    if crate::cache_timings::valid_pcm(chunk) && pcm.iter().all(|sample| sample.is_finite()) {
        schedule::Outcome::Oversized { frames: pcm.len().saturating_add(chunk.len()) as u64, rate }
    } else {
        schedule::Outcome::Unavailable
    }
}

struct WorkerLifetime { alive: Arc<AtomicBool>, done: Arc<AtomicBool>, unexpected: Arc<AtomicBool>, _permit: preload_workers::Worker }
impl Drop for WorkerLifetime {
    fn drop(&mut self) { exit::finish(&self.alive, &self.unexpected, &self.done); }
}

enum Preparation<'a> {
    Current(schedule::Ticket),
    Upcoming(reader_epub::speech_cursor::SpeechSentence<'a>),
}

pub struct Handle {
    alive: Arc<AtomicBool>,
    leokani_run: Arc<Mutex<Option<Arc<reader_tts::leokani::RunOptions>>>>,
    state: Arc<Mutex<schedule::ChapterPreload>>,
    /// Read and written under the cache lock so a seek's protection window
    /// changes atomically with cache pruning, without locking during disk I/O.
    cache_focus: Arc<AtomicUsize>,
    fast_playback: Arc<AtomicBool>,
    completed: Arc<Mutex<std::collections::BTreeSet<usize>>>,
    saved_audio: Option<PreparedDisk>,
    done: Arc<AtomicBool>,
    unexpected: Arc<AtomicBool>,
    book: Arc<Book>,
    voice: Arc<VoiceKey>,
    alignment: Option<model_cache::ModelKey>,
    chapter: usize,
    speed: u32,
    missing_pronunciation: bool,
    missing_word_timing: bool,
    alignment_load_failed: Arc<AtomicBool>,
    voice_loading: Arc<Mutex<Option<reader_tts::LoadStage>>>,
    wake: std::sync::mpsc::SyncSender<()>,
    activation: std::sync::mpsc::SyncSender<bool>,
    #[cfg(narrator_fast_cached_start)]
    retirement: Arc<retirement::Retirement>,
    #[cfg(feature = "reader-preload-alignment-handoff")]
    alignment_phase: Arc<handoff::AlignmentPhase>,
    #[cfg(feature = "reader-preload-alignment-handoff")]
    leokani_preparation_phase: Arc<handoff::AlignmentPhase>,
    #[cfg(feature = "experimental-long-preload-interrupt")]
    long_preparation: Arc<long_start::LongPreparation>,
    #[cfg(all(feature = "reader-preload-alignment-handoff", feature = "experimental-sky"))]
    sky_preparation_phase: Arc<handoff::AlignmentPhase>,
    worker: Option<std::thread::JoinHandle<()>>,
}

#[derive(Clone)]
pub struct Inventory {
    alive: Arc<AtomicBool>, state: Arc<Mutex<schedule::ChapterPreload>>,
    completed: Arc<Mutex<std::collections::BTreeSet<usize>>>, done: Arc<AtomicBool>, unexpected: Arc<AtomicBool>,
    book: Arc<Book>, voice: Arc<VoiceKey>, alignment: Option<model_cache::ModelKey>, chapter: usize, speed: u32,
    missing_pronunciation: bool,
    alignment_load_failed: Arc<AtomicBool>,
    voice_loading: Arc<Mutex<Option<reader_tts::LoadStage>>>,
    saved_audio: Option<PreparedDisk>,
}

pub struct Snapshot {
    pub retained: std::collections::BTreeSet<usize>,
    pub saved: std::collections::BTreeSet<usize>,
    pub saved_aligned: std::collections::BTreeSet<usize>,
    pub aligned: std::collections::BTreeSet<usize>,
    pub untimed: std::collections::BTreeSet<usize>,
    pub durations: crate::pace_estimate::CachedDurations,
    pub completed: std::collections::BTreeSet<usize>,
    pub waiting: usize,
    pub waiting_ranges: Vec<std::ops::Range<usize>>,
    pub preparing: Option<usize>,
    pub unavailable: usize,
    pub unavailable_sentences: std::collections::BTreeSet<usize>,
    pub cache_full: bool,
    pub waiting_for_alignment: bool,
    pub missing_pronunciation: bool,
    pub alignment_load_failed: bool,
    pub voice_loading: Option<reader_tts::LoadStage>,
}

impl Inventory {
    pub fn alive(&self) -> bool { self.alive.load(Ordering::Acquire) }
    pub fn done(&self) -> bool { self.done.load(Ordering::Acquire) }
    pub fn preparing(&self) -> Option<usize> { self.state.lock().ok()?.preparing() }
    pub fn exited_unexpectedly(&self) -> bool { exit::unexpected(&self.done, &self.unexpected) }
    pub fn completed(&self) -> Option<std::collections::BTreeSet<usize>> {
        self.completed.lock().ok().map(|completed| completed.clone())
    }
    pub fn retained(&self) -> Option<std::collections::BTreeSet<usize>> {
        let cache = SENTENCE_CACHE.lock().ok()?;
        Some(crate::sentence_cache::retained_locations(&cache, &self.book, &self.voice, |input| {
            match input {
                SentenceCacheInput::Leokani { speed_percent, .. } => *speed_percent == self.speed,
                SentenceCacheInput::Phonon { aligner } => crate::sentence_cache::matches_alignment_key(Some(self.alignment.as_ref()), aligner.as_ref()),
                SentenceCacheInput::Waveform { speed_percent, aligner } => *speed_percent == self.speed && crate::sentence_cache::matches_alignment_key(Some(self.alignment.as_ref()), aligner.as_ref()),
                #[cfg(feature = "experimental-sky")]
                SentenceCacheInput::Sky { speed_percent, aligner } => crate::sky_cache_policy::matches(self.speed, Some(self.alignment.as_ref()), *speed_percent, aligner.as_ref()),
            }
        }).into_iter().filter_map(|(chapter, sentence)| (chapter == self.chapter).then_some(sentence)).collect())
    }
    /// Cache and schedule use separate locks, so this is a live snapshot and
    /// may span a transition; the counts are not mutually exclusive totals.
    pub fn snapshot(&self) -> Option<Snapshot> {
        let (status, waiting_ranges, waiting_for_alignment, unavailable_sentences, oversized) = {
            let state = self.state.lock().ok()?;
            let (status, waiting_ranges) = state.snapshot();
            (status, waiting_ranges, state.waiting_for_alignment(), state.unavailable().clone(), state.oversized().clone())
        };
        let cache = SENTENCE_CACHE.lock().ok()?;
        let mut inventory = classify_retained(&cache, &self.book, &self.voice, |input| match input {
            SentenceCacheInput::Leokani { speed_percent, .. } => *speed_percent == self.speed,
            SentenceCacheInput::Phonon { aligner } => crate::sentence_cache::matches_alignment_key(Some(self.alignment.as_ref()), aligner.as_ref()),
            SentenceCacheInput::Waveform { speed_percent, aligner } => *speed_percent == self.speed && crate::sentence_cache::matches_alignment_key(Some(self.alignment.as_ref()), aligner.as_ref()),
            #[cfg(feature = "experimental-sky")]
            SentenceCacheInput::Sky { speed_percent, aligner } => crate::sky_cache_policy::matches(self.speed, Some(self.alignment.as_ref()), *speed_percent, aligner.as_ref()),
        });
        drop(cache);
        if let Some(disk) = &self.saved_audio {
            disk.include_saved(&mut inventory, &self.voice, self.speed, Some(self.alignment.as_ref()));
        }
        let in_chapter = |(chapter, sentence)| (chapter == self.chapter).then_some(sentence);
        let retained = inventory.locations.into_iter().filter_map(in_chapter).collect();
        let saved = inventory.saved.into_iter().filter_map(in_chapter).collect();
        let saved_aligned = inventory.saved_aligned.into_iter().filter_map(in_chapter).collect();
        let aligned = inventory.aligned.into_iter().filter_map(in_chapter).collect();
        let untimed = inventory.untimed.into_iter().filter_map(in_chapter).collect();
        for (sentence, (frames, rate)) in oversized {
            inventory.durations.record_cache_limit((self.chapter, sentence), frames, rate);
        }
        let completed = self.completed()?;
        Some(Snapshot { retained, saved, saved_aligned, aligned, untimed, durations: inventory.durations, completed, waiting: status.waiting, waiting_ranges,
            preparing: status.preparing, unavailable: status.unavailable, unavailable_sentences, cache_full: status.cache_full, waiting_for_alignment,
            missing_pronunciation: self.missing_pronunciation,
            alignment_load_failed: self.alignment_load_failed.load(Ordering::Acquire),
            voice_loading: self.voice_loading.lock().ok().and_then(|stage| *stage) })
    }
}

impl Handle {
    pub fn missing_word_timing(&self) -> bool { self.missing_word_timing }
    /// A wait is useful only for the exact current sentence already aligning.
    #[cfg(feature = "reader-preload-alignment-handoff")]
    pub fn aligning(&self, book: &Arc<Book>, chapter: usize, sentence: usize, speed: u32)
        -> Option<Box<dyn Fn() -> bool + Send + 'static>> {
        if !self.matches(book, chapter, speed) || !self.voice.voice.forced_alignment()
            || !self.alignment_phase.is_aligning(sentence) { return None; }
        let phase = self.alignment_phase.clone();
        let alive = self.alive.clone();
        Some(Box::new(move || alive.load(Ordering::Acquire) && phase.is_aligning(sentence)))
    }

    /// Only an exact Leokani request can reuse this in-flight result.
    #[cfg(feature = "reader-preload-alignment-handoff")]
    pub fn leokani_preparing(&self, book: &Arc<Book>, chapter: usize, sentence: usize, speed: u32)
        -> Option<Box<dyn Fn() -> bool + Send + 'static>> {
        if !self.matches(book, chapter, speed) || self.voice.voice != Voice::Leokani
            || !self.leokani_preparation_phase.is_aligning(sentence) { return None; }
        let phase = self.leokani_preparation_phase.clone();
        let alive = self.alive.clone();
        Some(Box::new(move || alive.load(Ordering::Acquire) && phase.is_aligning(sentence)))
    }

    /// Prefer foreground playback while multiple chunks remain. Waiting
    /// can cost several model calls, even when the chapter cache cannot
    /// retain the finished sentence.
    #[cfg(feature = "reader-preload-alignment-handoff")]
    pub fn leokani_preparing_for_play(&self, book: &Arc<Book>, chapter: usize, sentence: usize, speed: u32)
        -> Option<Box<dyn Fn() -> bool + Send + 'static>> {
        let preparing = self.leokani_preparing(book, chapter, sentence, speed)?;
        #[cfg(feature = "experimental-long-preload-interrupt")]
        {
            let long = self.long_preparation.clone();
            Some(Box::new(move || {
                if !preparing() { return false; }
                let interrupt = long.should_stream(sentence);
                #[cfg(feature = "diagnostic-preload-timing")]
                if interrupt { log::info!("preload_contention stream_long_on_play sentence={sentence}"); }
                !interrupt
            }))
        }
        #[cfg(not(feature = "experimental-long-preload-interrupt"))]
        { Some(preparing) }
    }

    /// Only the same in-flight Sky sentence can be reused by playback. The
    /// cache still checks model, voice, speed, source and alignment identities.
    #[cfg(all(feature = "reader-preload-alignment-handoff", feature = "experimental-sky"))]
    pub fn sky_preparing(&self, book: &Arc<Book>, chapter: usize, sentence: usize, speed: u32)
        -> Option<Box<dyn Fn() -> bool + Send + 'static>> {
        if !self.matches(book, chapter, speed) || self.voice.voice != Voice::Sky
            || !self.sky_preparation_phase.is_aligning(sentence) { return None; }
        let phase = self.sky_preparation_phase.clone();
        let alive = self.alive.clone();
        Some(Box::new(move || alive.load(Ordering::Acquire) && phase.is_aligning(sentence)))
    }

    /// Release the worker only after the reader accepts this request.
    pub fn activate(&self) { let _ = self.activation.try_send(true); }
    pub fn running(&self) -> bool { self.alive.load(Ordering::Acquire) }
    pub fn uses_phonon(&self) -> bool { self.running() && self.voice.voice == Voice::Phonon }
    pub fn times_own_words(&self) -> bool { self.running() && self.voice.voice.model_word_timing() }

    pub fn set_playback_speed(&self, percent: u32) {
        let fast = percent >= 150;
        if self.fast_playback.swap(fast, Ordering::AcqRel) != fast {
            let _ = self.wake.try_send(());
        }
    }
    pub fn matches(&self, book: &Arc<Book>, chapter: usize, speed: u32) -> bool {
        self.alive.load(Ordering::Acquire) && Arc::ptr_eq(&self.book, book)
            && self.chapter == chapter
            && crate::generation_speed::same_preparation(self.voice.voice.fixed_generation_speed(), self.speed, speed)
    }
    pub fn inventory(&self) -> Inventory {
        Inventory { alive: self.alive.clone(), state: self.state.clone(), completed: self.completed.clone(), done: self.done.clone(), unexpected: self.unexpected.clone(), book: self.book.clone(), voice: self.voice.clone(), alignment: self.alignment.clone(),
            chapter: self.chapter, speed: self.speed, missing_pronunciation: self.missing_pronunciation,
            alignment_load_failed: self.alignment_load_failed.clone(), voice_loading: self.voice_loading.clone(),
            saved_audio: self.saved_audio.clone() }
    }
    pub fn owns(&self, inventory: &Inventory) -> bool { Arc::ptr_eq(&self.alive, &inventory.alive) }
    pub fn prioritize(&self, sentence: usize) {
        let Some(retained) = self.retained() else { return; };
        if let Ok(mut state) = self.state.lock() {
            if !retained.contains(&sentence) { state.evicted(sentence); }
            state.prioritize(sentence);
        }
        let _ = self.wake.try_send(());
    }

    pub fn replan_from(&self, sentence: usize) {
        self.replan(sentence, false);
    }

    pub fn retry_failures(&self, sentence: usize) {
        self.replan(sentence, true);
    }

    fn replan(&self, sentence: usize, retry_all_failures: bool) {
        // Keep focus and cache pruning in one order so a newer backward
        // selection cannot be overwritten by an older forward cleanup.
        let Ok(mut state) = self.state.lock() else { return; };
        let retained = {
            let Ok(mut cache) = SENTENCE_CACHE.lock() else { return; };
            self.cache_focus.store(sentence, Ordering::Relaxed);
            crate::sentence_cache::focus_preload(&mut cache, &self.book, &self.voice, self.chapter, |input| match input {
                SentenceCacheInput::Leokani { speed_percent, .. } => *speed_percent == self.speed,
                SentenceCacheInput::Phonon { aligner } => crate::sentence_cache::matches_alignment_key(Some(self.alignment.as_ref()), aligner.as_ref()),
                SentenceCacheInput::Waveform { speed_percent, aligner } => *speed_percent == self.speed && crate::sentence_cache::matches_alignment_key(Some(self.alignment.as_ref()), aligner.as_ref()),
                #[cfg(feature = "experimental-sky")]
                SentenceCacheInput::Sky { speed_percent, aligner } => crate::sky_cache_policy::matches(self.speed, Some(self.alignment.as_ref()), *speed_percent, aligner.as_ref()),
            });
            crate::sentence_cache::retained_locations(&cache, &self.book, &self.voice, |input| match input {
                SentenceCacheInput::Leokani { speed_percent, .. } => *speed_percent == self.speed,
                SentenceCacheInput::Phonon { aligner } => crate::sentence_cache::matches_alignment_key(Some(self.alignment.as_ref()), aligner.as_ref()),
                SentenceCacheInput::Waveform { speed_percent, aligner } => *speed_percent == self.speed && crate::sentence_cache::matches_alignment_key(Some(self.alignment.as_ref()), aligner.as_ref()),
                #[cfg(feature = "experimental-sky")]
                SentenceCacheInput::Sky { speed_percent, aligner } => crate::sky_cache_policy::matches(self.speed, Some(self.alignment.as_ref()), *speed_percent, aligner.as_ref()),
            }).into_iter().filter_map(|(chapter, sentence)| (chapter == self.chapter).then_some(sentence)).collect()
        };
        if retry_all_failures { state.retry_failures(sentence, &retained); }
        else { state.replan_from(sentence, &retained); }
        drop(state);
        let _ = self.wake.try_send(());
    }

    /// Report actual cache inventory, not the scheduler's historical
    /// successes. LRU eviction and memory trimming are reflected immediately.
    /// A retained entry still may not match a later frontend input.
    pub fn retained(&self) -> Option<std::collections::BTreeSet<usize>> {
        self.inventory().retained()
    }

    /// Stop accepting new tickets while allowing an already-selected one to
    /// complete. Keep this handle until `inventory().done()`; dropping it is
    /// still an immediate cancellation. Callers can cancel it at any time.
    #[cfg(narrator_fast_cached_start)]
    pub fn retire_after_current(&self) -> bool {
        let retired = self.retirement.retire();
        if retired {
            // A handle retired before activation must also be able to exit.
            let _ = self.activation.try_send(true);
            let _ = self.wake.try_send(());
        }
        retired
    }

    #[cfg(narrator_fast_cached_start)]
    pub fn retiring(&self) -> bool { self.retirement.retired() }

    pub fn cancel(&self) {
        // Serialize cancellation with cache admission: an inference that
        // finishes after cancel returns cannot insert a stale result.
        crate::cache_admission::cancel(&SENTENCE_CACHE, &self.alive);
        // The alive check and run registration share a lock with cancellation.
        let run = self.leokani_run.lock().ok().and_then(|run| run.clone());
        if let Some(run) = run {
            if let Err(error) = run.terminate() { log::warn!("Could not terminate chapter preparation: {error}"); }
        }
        if let Ok(mut state) = self.state.lock() { state.cancel(); }
        let _ = self.activation.try_send(false);
        let _ = self.wake.try_send(());
    }

    /// Wait on a background thread before replacing model files. Ordinary
    /// playback cancellation does not join; an inference may still be
    /// finishing when playback acquires the shared speech lock.
    pub fn cancel_and_wait(mut self) -> Result<(), String> {
        self.cancel();
        self.worker.take().map_or(Ok(()), |worker| worker.join().map_err(|_| "Chapter preload worker failed".into()))
    }
}
impl Drop for Handle { fn drop(&mut self) { self.cancel(); } }

/// The caller owns the book and must replace/cancel this handle on book,
/// chapter, voice, speed, model, or lifecycle changes. This entry point is for
/// either voice or Auto. Playback resolves Auto again when it starts; model
/// keys fence reuse if the installed models or choice changed.
pub fn start(book: Arc<Book>, chapter: usize, start: usize, speed: u32, preference: Voice, precise_word_timing: bool,
    alive: Arc<AtomicBool>, storage: (Arc<Library>, Option<String>, SavedSpeech)) -> Result<Handle, String> {
    if !alive.load(Ordering::Acquire) { return Err("Chapter preload cancelled".into()); }
    if !crate::generation_speed::valid(speed) { return Err("Unsupported generation speed".into()); }
    #[cfg(feature = "experimental-preload-disk-cache")]
    initialize_preload_disk();
    let permit = workers().worker().ok_or("Model installation in progress")?;
    let total = book.chapters.get(chapter).ok_or("Chapter unavailable")?.sentences.len();
    let paths = Paths { phonon: model_path()?, align: align_model_path()?,
        leokani: path_method(2)?, paradee: path_method(8)?, espeak: path_method(3)?, espeak_data: path_method(4)?,
        #[cfg(feature = "experimental-sky")]
        sky: path_method(7)?,
        #[cfg(feature = "reader-spooled-prefetch")]
        prefetch_cache: None,
    };
    let selected = resolve_voice(preference, &paths)?;
    let missing_pronunciation = selected == Voice::Leokani
        && crate::leokani_assets::context_files_missing(std::path::Path::new(&paths.leokani));
    if selected == Voice::Phonon && cfg!(feature = "experimental-phonon-chapter-headings") {
        return Err("Chapter preload does not support experimental heading rewriting".into());
    }
    let alignment_files = [std::path::Path::new(&paths.align).join("model_int8.onnx"),
        std::path::Path::new(&paths.align).join("vocab.json")];
    let missing_word_timing = selected.forced_alignment() && precise_word_timing
        && !alignment_files.iter().all(|p| p.is_file());
    let alignment = if selected.forced_alignment() && precise_word_timing && !missing_word_timing {
        Some(model_cache::ModelKey::inspect(&alignment_files).map_err(|e| e.to_string())?)
    } else { None };
    let voice = Arc::new(voice_key(selected, &paths)?);
    let cache_disk = PreparedDisk::for_book(storage.0, storage.1, storage.2);
    let saved_audio = cache_disk.clone();
    if !alive.load(Ordering::Acquire) { return Err("Chapter preload cancelled".into()); }
    let state = Arc::new(Mutex::new(schedule::ChapterPreload::default()));
    let cache_focus = Arc::new(AtomicUsize::new(start));
    let worker_cache_focus = cache_focus.clone();
    let fast_playback = Arc::new(AtomicBool::new(false));
    let worker_fast_playback = fast_playback.clone();
    let completed = Arc::new(Mutex::new(std::collections::BTreeSet::new()));
    let done = Arc::new(AtomicBool::new(false));
    let unexpected = Arc::new(AtomicBool::new(false));
    let alignment_load_failed = Arc::new(AtomicBool::new(false));
    state.lock().map_err(|_| "Preload state unavailable")?.replace(chapter, total, start);
    let worker_alive = alive.clone();
    let leokani_run = Arc::new(Mutex::new(None));
    let worker_leokani_run = leokani_run.clone();
    let worker_state = state.clone();
    let worker_completed = completed.clone();
    let worker_done = done.clone();
    let worker_unexpected = unexpected.clone();
    let worker_alignment_load_failed = alignment_load_failed.clone();
    let voice_loading = Arc::new(Mutex::new(None));
    let worker_voice_loading = voice_loading.clone();
    let worker_book = book.clone();
    let worker_voice = voice.clone();
    let worker_alignment = alignment.clone();
    let (wake, wake_rx) = std::sync::mpsc::sync_channel::<()>(1);
    let (activation, activation_rx) = activation::channel();
    #[cfg(narrator_fast_cached_start)]
    let retirement = Arc::new(retirement::Retirement::default());
    #[cfg(narrator_fast_cached_start)]
    let worker_retirement = retirement.clone();
    #[cfg(feature = "reader-preload-alignment-handoff")]
    let alignment_phase = Arc::new(handoff::AlignmentPhase::default());
    #[cfg(feature = "reader-preload-alignment-handoff")]
    let worker_alignment_phase = alignment_phase.clone();
    #[cfg(feature = "reader-preload-alignment-handoff")]
    let leokani_preparation_phase = Arc::new(handoff::AlignmentPhase::default());
    #[cfg(feature = "reader-preload-alignment-handoff")]
    let worker_leokani_preparation_phase = leokani_preparation_phase.clone();
    #[cfg(feature = "experimental-long-preload-interrupt")]
    let long_preparation = Arc::new(long_start::LongPreparation::default());
    #[cfg(feature = "experimental-long-preload-interrupt")]
    let worker_long_preparation = long_preparation.clone();
    #[cfg(all(feature = "reader-preload-alignment-handoff", feature = "experimental-sky"))]
    let sky_preparation_phase = Arc::new(handoff::AlignmentPhase::default());
    #[cfg(all(feature = "reader-preload-alignment-handoff", feature = "experimental-sky"))]
    let worker_sky_preparation_phase = sky_preparation_phase.clone();
    let worker = std::thread::Builder::new().name("chapter-preload".into()).spawn(move || {
        let _lifetime = WorkerLifetime { alive: worker_alive.clone(), done: worker_done, unexpected: worker_unexpected, _permit: permit };
        if !activation::wait(activation_rx, &worker_alive) { return; }
        let book = worker_book;
        let Some(lookup) = reader_epub::speech_cursor::ChapterSpeechLookup::new(&book, chapter) else { return; };
        let mut following = (selected == Voice::Leokani).then(|| {
            let mut cursor = reader_epub::speech_cursor::SpeechCursor::new(&book, chapter, total).peekable();
            let next_chapter = cursor.peek().map(|item| item.chapter);
            cursor.take_while(move |item| Some(item.chapter) == next_chapter).take(3)
        });
        // Upcoming chapters may use spare cache space. Current chapter PCM
        // and previously saved audio keep their existing priority.
        let following_focus = AtomicUsize::new(usize::MAX);
        let voice = worker_voice;
        let mut cache_generation = generation::Generation::default();
        #[cfg(feature = "diagnostic-preload-retry-once")]
        let mut retry_probe_fail_once = true;
        while worker_alive.load(Ordering::Acquire) {
            #[cfg(narrator_fast_cached_start)]
            let visible = foreground().wait_while(&worker_alive, || !worker_retirement.retired());
            #[cfg(not(narrator_fast_cached_start))]
            let visible = foreground().wait(&worker_alive);
            if !visible {
                #[cfg(narrator_fast_cached_start)]
                if worker_retirement.retired() { worker_alive.store(false, Ordering::Release); }
                break;
            }
            // Never wait on the speech mutex: playback owns it for the whole
            // session, and preloading must not acquire a second model.
            let mut guard = match PLAYBACK.try_lock() {
                Ok(guard) => guard,
                Err(std::sync::TryLockError::WouldBlock) => { std::thread::sleep(Duration::from_millis(100)); continue; }
                Err(std::sync::TryLockError::Poisoned(_)) => break,
            };
            if !worker_alive.load(Ordering::Acquire) { break; }
            if !foreground().visible() { drop(guard); continue; }
            if voice_key(selected, &paths).ok().as_ref() != Some(voice.as_ref()) { break; }
            if worker_alignment.as_ref().is_some_and(|key| model_cache::ModelKey::inspect(&alignment_files).ok().as_ref() != Some(key)) { break; }
            #[cfg(feature = "experimental-preload-disk-cache")]
            let mut refresh_disk = false;
            if let Ok(mut state) = worker_state.lock() {
                if let Ok(mut cache) = SENTENCE_CACHE.lock() {
                    if cache_generation.changed(cache.generation()) {
                        #[cfg(feature = "experimental-preload-disk-cache")]
                        { refresh_disk = true; }
                        let retained = crate::sentence_cache::retained_locations(&cache, &book, &voice, |input| match input {
                            SentenceCacheInput::Leokani { speed_percent, .. } => *speed_percent == speed,
                            SentenceCacheInput::Phonon { aligner } => worker_alignment.as_ref() == aligner.as_ref(),
                            SentenceCacheInput::Waveform { speed_percent, aligner } => *speed_percent == speed && worker_alignment.as_ref() == aligner.as_ref(),
                            #[cfg(feature = "experimental-sky")]
                            SentenceCacheInput::Sky { speed_percent, aligner } => crate::sky_cache_policy::matches(speed, Some(worker_alignment.as_ref()), *speed_percent, aligner.as_ref()),
                        }).into_iter().filter_map(|(c, sentence)| (c == chapter).then_some(sentence)).collect();
                        state.recover_after_trim(&retained);
                        #[cfg(feature = "diagnostic-preload-timing")]
                        log::info!("preload_test_trim_recovered chapter={chapter} focus={} unavailable={}", state.focus(), state.unavailable().len());
                    }
                }
            }
            // Never acquire the spool-owner lock while holding the cache or
            // schedule lock: cache invalidation takes owner before cache.
            #[cfg(feature = "experimental-preload-disk-cache")]
            if refresh_disk { initialize_preload_disk(); }
            let mut select = || {
                let mut state = worker_state.lock().ok()?;
                if let Some(upcoming) = following.as_mut().filter(|_| worker_fast_playback.load(Ordering::Acquire)) {
                    if let Some(ticket) = state.next_forward() {
                        return Some(Preparation::Current(ticket));
                    }
                    if state.can_prepare_upcoming() {
                        if let Some(item) = upcoming.next() {
                            return Some(Preparation::Upcoming(item));
                        }
                    }
                }
                state.next().map(Preparation::Current)
            };
            #[cfg(narrator_fast_cached_start)]
            let request = worker_retirement.next(&mut select);
            #[cfg(not(narrator_fast_cached_start))]
            let request = select();
            #[cfg(narrator_fast_cached_start)]
            if request.is_none() && worker_retirement.retired() {
                worker_alive.store(false, Ordering::Release);
                break;
            }
            let (ticket, item) = match request {
                Some(Preparation::Current(ticket)) => match lookup.get(ticket.sentence) {
                    Some(item) => (Some(ticket), item),
                    None => {
                        drop(guard);
                        if let Ok(mut state) = worker_state.lock() { state.finish(ticket, schedule::Outcome::Skipped); }
                        continue;
                    }
                },
                Some(Preparation::Upcoming(item)) => (None, item),
                None => {
                    drop(guard);
                    loop {
                        match wake_rx.recv_timeout(Duration::from_secs(1)) {
                            Ok(()) => break,
                            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                if !worker_alive.load(Ordering::Acquire) { return; }
                                if !foreground().visible() { break; }
                                let unchanged = SENTENCE_CACHE.lock().ok()
                                    .is_some_and(|cache| cache_generation.is_current(cache.generation()));
                                if !unchanged { break; }
                            }
                        }
                    }
                    continue;
                }
            };
            let chapter = item.chapter;
            let sentence = item.sentence;
            let speculative = ticket.is_none();
            let cache_focus = if speculative { &following_focus } else { &worker_cache_focus };
            #[cfg(feature = "benchmark-sentence-cache")]
            log::info!("preload_ticket chapter={chapter} sentence={sentence} visible={}", foreground().visible());
            #[cfg(feature = "diagnostic-preload-retry")]
            if let Some(ticket) = ticket {
                log::info!("retry_probe ticket chapter={chapter} sentence={sentence} attempt={}", ticket.attempt);
            }
            #[cfg(feature = "diagnostic-preload-retry-once")]
            let retry_probe_forced = !speculative && sentence == 1 && std::mem::take(&mut retry_probe_fail_once);
            #[cfg(not(feature = "diagnostic-preload-retry-once"))]
            let retry_probe_forced = false;
            let restore = |key: &SentenceCacheKey, rate, generation| {
                let cached = cache_disk.as_ref()?.load(key, rate, item.text, item.source_offset, &worker_alive, &worker_alive)?;
                let outcome = cache_sentence(generation, key.clone(), rate, &cached.pcm, &cached.words,
                    item.text, item.source_offset, &worker_alive, Some(cache_focus), cached.warning, None);
                if outcome == crate::sentence_cache::RoomInsert::Inserted && key.sentence == worker_cache_focus.load(Ordering::Relaxed) {
                    log::info!("Restored saved speech for chapter {} sentence {} with {} word intervals", key.chapter, key.sentence, cached.words.len());
                }
                use crate::sentence_cache::RoomInsert;
                match outcome {
                    RoomInsert::Full | RoomInsert::Oversized { .. } => Some(schedule::Outcome::Saved),
                    RoomInsert::Invalid => None,
                    outcome => Some(cache_outcome(outcome)),
                }
            };
            let retained = if retry_probe_forced { Ok(schedule::Outcome::Unavailable) } else { (|| -> Result<schedule::Outcome, String> {
                let engine = guard.get_or_try_load(voice.as_ref().clone(), || load_voice_engine(selected, &paths, |stage| {
                    if let Ok(mut shared) = worker_voice_loading.lock() { *shared = stage; }
                }))?;
                if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                // Alignment contention is transient. Check before expensive
                // synthesis, then release the lock so playback is not blocked
                // during inference. A later race is handled the same way.
                if worker_alignment.is_some() {
                    match ALIGNER.try_lock() {
                        Ok(guard) => drop(guard),
                        Err(std::sync::TryLockError::WouldBlock) => return Ok(schedule::Outcome::RetryAlignment),
                        Err(std::sync::TryLockError::Poisoned(_)) => return Err("Alignment engine unavailable".into()),
                    }
                    if let (Some(ticket), Ok(mut state)) = (ticket, worker_state.lock()) { state.alignment_available(ticket); }
                }
                #[cfg(feature = "experimental-sky")]
                if let VoiceEngine::Sky(engine) = engine {
                    let rate = model_rate::validate(engine.tts.sample_rate())?;
                    let key = SentenceCacheKey { book: Arc::downgrade(&book), voice: voice.clone(), chapter,
                        sentence: sentence, input: SentenceCacheInput::Sky {
                            speed_percent: speed, aligner: worker_alignment.clone() } };
                    let generation = {
                        let mut cache = SENTENCE_CACHE.lock().map_err(|_| "Sentence cache unavailable")?;
                        if cache.get(&key).is_some_and(|entry| model_rate::cache_compatible(entry.sample_rate, rate)) { return Ok(schedule::Outcome::Retained); }
                        cache.generation()
                    };
                    if let Some(outcome) = restore(&key, rate, generation) { return Ok(outcome); }
                    let mut pcm = Vec::new();
                    let mut oversized = None;
                    #[cfg(feature = "reader-preload-alignment-handoff")]
                    let _preparation = worker_sky_preparation_phase.begin(sentence);
                    #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                    log::info!("preload_contention sky_synthesis_begin sentence={}", sentence);
                    let complete = engine.tts.stream_text(item.text, speed as f64 / 100.,
                        |text| engine.frontend.phonemize_sky(text),
                        || worker_alive.load(Ordering::Acquire),
                        |samples, _, _| {
                            if pcm.len().checked_add(samples.len()).is_none_or(|len| len > 24_000 * 20) {
                                oversized = Some(oversized_audio(&pcm, samples, rate));
                                return false;
                            }
                            if pcm.try_reserve(samples.len()).is_err() { return false; }
                            pcm.extend_from_slice(samples); true
                        }).map_err(|e| e.to_string())?;
                    #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                    log::info!("preload_contention sky_synthesis_end sentence={} complete={complete}", sentence);
                    if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                    if let Some(outcome) = oversized { return Ok(outcome); }
                    if !complete || pcm.is_empty() { return Ok(schedule::Outcome::Unavailable); }
                    #[cfg(feature = "reader-preload-alignment-handoff")]
                    let mut sky_alignment_phase = None;
                    let words = if let Some(alignment_key) = worker_alignment.as_ref() {
                        if rate != 24_000 { return Ok(schedule::Outcome::Unavailable); }
                        let candidates = reader_tts::sky_transcript::candidate_words(item.text, |text| engine.frontend.phonemize_sky(text));
                        let candidates = match candidates {
                            Ok(words) => words,
                            Err(error) if error.is::<reader_tts::sky_transcript::UnsupportedTranscript>() => {
                                if !worker_alive.load(Ordering::Acquire)
                                    || voice_key(selected, &paths).ok().as_ref() != Some(voice.as_ref())
                                    || model_cache::ModelKey::inspect(&alignment_files).ok().as_ref() != Some(alignment_key) {
                                    return Ok(schedule::Outcome::Unavailable);
                                }
                                return Ok(cache_outcome(cache_sentence(generation, key, rate, &pcm, &[], item.text,
                                    item.source_offset, &worker_alive, Some(cache_focus), Some(SKY_SENTENCE_WARNING), cache_disk.as_ref())));
                            }
                            Err(error) => return Err(error.to_string()),
                        };
                        let words = candidates.into_iter().map(|word| reader_align::SpokenWord {
                                spoken: word.spoken, source: word.source,
                            }).collect::<Vec<_>>();
                        let mut align_guard = match ALIGNER.try_lock() {
                            Ok(guard) => guard,
                            Err(std::sync::TryLockError::WouldBlock) => return Ok(schedule::Outcome::RetryAlignment),
                            Err(std::sync::TryLockError::Poisoned(_)) => return Err("Alignment engine unavailable".into()),
                        };
                        let result = align_guard.get_or_try_load(alignment_key.clone(), ||
                            reader_align::Wav2VecAligner::load(&alignment_files[0], &alignment_files[1]).map_err(|e| e.to_string()));
                        worker_alignment_load_failed.store(result.is_err(), Ordering::Release);
                        let aligner = result?;
                        if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                        #[cfg(feature = "reader-preload-alignment-handoff")]
                        { sky_alignment_phase = worker_alignment_phase.begin(sentence); }
                        #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                        log::info!("preload_contention sky_alignment_begin sentence={}", sentence);
                        let aligned = aligner.align_24khz(&pcm, &words)
                            .and_then(|words| reader_align::merge_display_intervals(&words)).map_err(|e| e.to_string())?;
                        #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                        log::info!("preload_contention sky_alignment_end sentence={}", sentence);
                        if aligned.is_empty() || model_cache::ModelKey::inspect(&alignment_files).ok().as_ref() != Some(alignment_key) {
                            return Ok(schedule::Outcome::Unavailable);
                        }
                        aligned.into_iter().map(|word| Some(TimedWord { chapter,
                            start: (word.start_seconds * rate as f64).round() as u64,
                            end: (word.end_seconds * rate as f64).round() as u64,
                            source: item.source_offset.checked_add(word.source.start)?..item.source_offset.checked_add(word.source.end)?,
                            timing_source: crate::highlight_transition::TimingSource::Alignment,
                        })).collect::<Option<Vec<_>>>().ok_or("Source offset overflow")?
                    } else { Vec::new() };
                    if !worker_alive.load(Ordering::Acquire) || voice_key(selected, &paths).ok().as_ref() != Some(voice.as_ref()) {
                        return Ok(schedule::Outcome::Unavailable);
                    }
                    let outcome = cache_outcome(cache_sentence(generation, key, rate, &pcm, &words, item.text, item.source_offset, &worker_alive, Some(cache_focus), None, cache_disk.as_ref()));
                    #[cfg(feature = "reader-preload-alignment-handoff")]
                    drop(sky_alignment_phase);
                    return Ok(outcome);
                }
                if matches!(engine, VoiceEngine::Phonon(_) | VoiceEngine::Waveform(_)) {
                    let rate = model_rate::validate(engine.sample_rate())?;
                    let input = if selected.is_waveform() {
                        SentenceCacheInput::Waveform { speed_percent: speed, aligner: worker_alignment.clone() }
                    } else { SentenceCacheInput::Phonon { aligner: worker_alignment.clone() } };
                    let key = SentenceCacheKey { book: Arc::downgrade(&book), voice: voice.clone(), chapter,
                        sentence, input };
                    let generation = {
                        let mut cache = SENTENCE_CACHE.lock().map_err(|_| "Sentence cache unavailable")?;
                        if cache.get(&key).is_some_and(|entry| model_rate::cache_compatible(entry.sample_rate, rate)) { return Ok(schedule::Outcome::Retained); }
                        cache.generation()
                    };
                    if let Some(outcome) = restore(&key, rate, generation) { return Ok(outcome); }
                    let paradee_nonverbal = selected.is_waveform() && reader_tts::paradee::is_nonverbal(item.text);
                    let words = if worker_alignment.is_some() && !paradee_nonverbal {
                        let words = alignment_transcript(selected.is_waveform(), item.text)?;
                        if words.is_empty() { return Ok(schedule::Outcome::Unavailable); }
                        words
                    } else { Vec::new() };
                    // The aligner accepts at most 20 seconds; voices with
                    // their own timings are bounded only by the cache.
                    let max_samples = if selected.model_word_timing() { SENTENCE_CACHE_BUDGET / std::mem::size_of::<f32>() }
                        else { 24_000 * 20 };
                    let mut own_words = Vec::new();
                    let mut pcm = Vec::new();
                    let mut rejected = false;
                    let mut oversized = None;
                    #[cfg(feature = "benchmark-preload-contention")]
                    log::info!("preload_contention phonon_synthesis_begin sentence={}", sentence);
                    let mut receive_pcm = |chunk: &[f32]| {
                        if !worker_alive.load(Ordering::Acquire) {
                            return false;
                        }
                        if pcm.len().checked_add(chunk.len()).is_none_or(|len| len > max_samples) {
                            oversized = Some(oversized_audio(&pcm, chunk, rate));
                            return false;
                        }
                        if pcm.try_reserve(chunk.len()).is_err() {
                            rejected = true;
                            return false;
                        }
                        pcm.extend_from_slice(chunk);
                        true
                    };
                    match engine {
                        VoiceEngine::Phonon(engine) => engine.stream(item.text, receive_pcm)
                            .map_err(|error| error.to_string())?,
                        VoiceEngine::Waveform(engine) => {
                            let speech = engine.synthesize(item.text, speed as f32 / 100.)?;
                            receive_pcm(&speech.pcm);
                            own_words = model_words(&speech.words, chapter, item.source_offset, 0);
                        }
                        _ => unreachable!("only waveform voices reach this path"),
                    }
                    #[cfg(feature = "benchmark-preload-contention")]
                    log::info!("preload_contention phonon_synthesis_end sentence={}", sentence);
                    if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                    if let Some(outcome) = oversized { return Ok(outcome); }
                    if rejected || pcm.is_empty() { return Ok(schedule::Outcome::Unavailable); }
                    let Some(alignment_key) = worker_alignment.as_ref().filter(|_| !paradee_nonverbal) else {
                        if voice_key(selected, &paths).ok().as_ref() != Some(voice.as_ref()) {
                            return Ok(schedule::Outcome::Unavailable);
                        }
                        return Ok(cache_outcome(cache_sentence(generation, key, rate, &pcm, &own_words, item.text, item.source_offset, &worker_alive, Some(cache_focus), None, cache_disk.as_ref())));
                    };
                    // Playback acquires PLAYBACK before ALIGNER; never wait for
                    // alignment while holding the voice lock on a busy system.
                    let mut align_guard = match ALIGNER.try_lock() {
                        Ok(guard) => guard,
                        Err(std::sync::TryLockError::WouldBlock) => return Ok(schedule::Outcome::RetryAlignment),
                        Err(std::sync::TryLockError::Poisoned(_)) => return Err("Alignment engine unavailable".into()),
                    };
                    let result = align_guard.get_or_try_load(alignment_key.clone(), ||
                        reader_align::Wav2VecAligner::load(&alignment_files[0], &alignment_files[1]).map_err(|e| e.to_string()));
                    worker_alignment_load_failed.store(result.is_err(), Ordering::Release);
                    let aligner = result?;
                    if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                    #[cfg(feature = "reader-preload-alignment-handoff")]
                    let _alignment_phase = worker_alignment_phase.begin(sentence);
                    #[cfg(feature = "benchmark-preload-contention")]
                    log::info!("preload_contention phonon_alignment_begin sentence={}", sentence);
                    let aligned = aligner.align_24khz(&pcm, &words)
                        .and_then(|words| reader_align::merge_display_intervals(&words)).map_err(|e| e.to_string())?;
                    #[cfg(feature = "benchmark-preload-contention")]
                    log::info!("preload_contention phonon_alignment_end sentence={}", sentence);
                    if aligned.is_empty() || !worker_alive.load(Ordering::Acquire)
                        || voice_key(selected, &paths).ok().as_ref() != Some(voice.as_ref())
                        || model_cache::ModelKey::inspect(&alignment_files).ok().as_ref() != Some(alignment_key) { return Ok(schedule::Outcome::Unavailable); }
                    let words = aligned.into_iter().map(|word| Some(TimedWord { chapter,
                        start: (word.start_seconds * rate as f64).round() as u64,
                        end: (word.end_seconds * rate as f64).round() as u64,
                        source: item.source_offset.checked_add(word.source.start)?..item.source_offset.checked_add(word.source.end)?,
                        timing_source: crate::highlight_transition::TimingSource::Alignment,
                    })).collect::<Option<Vec<_>>>().ok_or("Source offset overflow")?;
                    return Ok(cache_outcome(cache_sentence(generation, key, rate, &pcm, &words, item.text, item.source_offset, &worker_alive, Some(cache_focus), None, cache_disk.as_ref())));
                }
                let VoiceEngine::Leokani(engine) = engine else { return Err("Unexpected voice engine".into()); };
                // Keep this phase live through cache admission, including
                // pronunciation work and all failure paths.
                #[cfg(feature = "reader-preload-alignment-handoff")]
                let _preparation = (!speculative).then(|| worker_leokani_preparation_phase.begin(sentence));
                #[cfg(feature = "experimental-long-preload-interrupt")]
                let long_guard = if speculative { None } else { worker_long_preparation.begin(sentence) };
                let rate = model_rate::validate(engine.tts.sample_rate())?;
                if engine.contextual.is_none() {
                    engine.contextual = reader_tts::g2p_context::ContextG2p::load(
                        std::path::Path::new(&paths.leokani).join("g2p")).ok();
                }
                let phonemized = reader_tts::espeak::phonemize_prefer_context(
                    engine.contextual.as_mut(), &engine.frontend, item.text).map_err(|e| e.to_string())?;
                if engine.tts.has_unsupported_phonemes(&phonemized.phonemes) { return Ok(schedule::Outcome::Unavailable); }
                let long_sentence = engine.tts.token_count(&phonemized.phonemes) > 400;
                if speculative && long_sentence { return Ok(schedule::Outcome::Skipped); }
                #[cfg(feature = "diagnostic-preload-retry")]
                log::info!("long_preload_probe chapter={} sentence={} tokens={} long={long_sentence}", chapter, sentence, engine.tts.token_count(&phonemized.phonemes));
                let key = SentenceCacheKey { book: Arc::downgrade(&book), voice: voice.clone(), chapter,
                    sentence: sentence, input: SentenceCacheInput::Leokani {
                        phonemes: phonemized.phonemes.clone(), provenance: phonemized.provenance.clone(),
                        provenance_complete: phonemized.provenance_complete, speed_percent: speed } };
                let generation = {
                    let mut cache = SENTENCE_CACHE.lock().map_err(|_| "Sentence cache unavailable")?;
                    if cache.get(&key).is_some_and(|entry| model_rate::cache_compatible(entry.sample_rate, rate)) { return Ok(schedule::Outcome::Retained); }
                    cache.generation()
                };
                if let Some(outcome) = restore(&key, rate, generation) { return Ok(outcome); }
                #[cfg(feature = "experimental-long-preload-interrupt")]
                if long_sentence {
                    if let Some(guard) = &long_guard { guard.set_prefer_streaming(true); }
                }
                #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                log::info!("preload_contention leokani_synthesis_begin sentence={}", sentence);
                if long_sentence {
                    // Playback uses this same chunk planner for long phrases.
                    // Retain only a complete, bounded concatenation; never
                    // publish partial audio after cancellation or a size limit.
                    let max_samples = SENTENCE_CACHE_BUDGET / std::mem::size_of::<f32>();
                    let mut pcm = Vec::new();
                    let mut oversized = None;
                    let mut words = Vec::new();
                    let mut incomplete = !phonemized.provenance_complete;
                    let mut last_source_end = item.source_offset;
                    let run = Arc::new(reader_tts::leokani::RunOptions::new().map_err(|e| e.to_string())?);
                    {
                        let mut active = worker_leokani_run.lock().map_err(|_| "Preload run unavailable")?;
                        if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                        *active = Some(run.clone());
                    }
                    let progress = engine.tts.stream_phonemes_chunked_audio_fallback_with_options(
                        item.text, &phonemized.phonemes, speed as f32 / 100., phonemized.provenance.as_deref(), Some(&run),
                        |chunk, mapped_provenance| {
                            if !worker_alive.load(Ordering::Acquire) || chunk.start_sample != pcm.len() {
                                return Ok(false);
                            }
                            if pcm.len().checked_add(chunk.audio.pcm.len()).is_none_or(|size| size > max_samples) {
                                oversized = Some(oversized_audio(&pcm, &chunk.audio.pcm, rate));
                                return Ok(false);
                            }
                            #[cfg(feature = "experimental-long-preload-interrupt")]
                            if chunk.remaining_chunks <= 1 {
                                if let Some(guard) = &long_guard { guard.set_prefer_streaming(false); }
                            }
                            let mapped = leokani_chunk_mapping::best_effort(item.text, &phonemized.phonemes,
                                chunk.phoneme_bytes.clone(), &chunk.audio, phonemized.provenance.as_deref(), mapped_provenance);
                            incomplete |= mapped.as_ref().is_none_or(|mapped| mapped.omitted_source_ranges > 0);
                            let mut local = mapped.map(|mapped| mapped.words).unwrap_or_default().into_iter().map(|word| {
                                let start = item.source_offset.checked_add(word.source_bytes.start)?;
                                let end = item.source_offset.checked_add(word.source_bytes.end)?;
                                Some(TimedWord { chapter, start: word.samples.start as u64, end: word.samples.end as u64,
                                    source: start..end, timing_source: crate::highlight_transition::TimingSource::Model })
                            }).collect::<Option<Vec<_>>>().ok_or("Source offset overflow")?;
                            if crate::cache_timings::valid_after(item.text, item.source_offset, chunk.audio.pcm.len(),
                                last_source_end, local.iter().map(|word| (word.source.clone(), word.start, word.end))) {
                                last_source_end = local.last().map_or(last_source_end, |word| word.source.end);
                                let offset = chunk.start_sample as u64;
                                for word in &mut local {
                                    word.start = word.start.checked_add(offset).ok_or("Word offset overflow")?;
                                    word.end = word.end.checked_add(offset).ok_or("Word offset overflow")?;
                                }
                                words.extend(local);
                            } else { incomplete = true; }
                            pcm.extend_from_slice(&chunk.audio.pcm);
                            Ok(true)
                        });
                    if let Ok(mut active) = worker_leokani_run.lock() { *active = None; }
                    if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                    let progress = progress.map_err(|error| error.to_string())?;
                    if let Some(outcome) = oversized { return Ok(outcome); }
                    if !progress.completed || progress.samples != pcm.len() || !worker_alive.load(Ordering::Acquire)
                        || voice_key(Voice::Leokani, &paths).ok().as_ref() != Some(voice.as_ref()) {
                        return Ok(schedule::Outcome::Unavailable);
                    }
                    let warning = leokani_warning::message(false, incomplete);
                    #[cfg(feature = "diagnostic-preload-retry")]
                    log::info!("long_preload_probe complete chapter={} sentence={} frames={} words={} incomplete={incomplete}", chapter, sentence, pcm.len(), words.len());
                    return Ok(cache_outcome(cache_sentence(generation, key, rate, &pcm, &words, item.text,
                        item.source_offset, &worker_alive, Some(cache_focus), warning, cache_disk.as_ref())));
                }
                let run = Arc::new(reader_tts::leokani::RunOptions::new().map_err(|e| e.to_string())?);
                {
                    let mut active = worker_leokani_run.lock().map_err(|_| "Preload run unavailable")?;
                    if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                    *active = Some(run.clone());
                }
                let result = engine.tts.synthesize_sentence_with_options(item.text, &phonemized, speed as f32 / 100., Some(&run));
                if let Ok(mut active) = worker_leokani_run.lock() { *active = None; }
                if !worker_alive.load(Ordering::Acquire) { return Ok(schedule::Outcome::Unavailable); }
                let result = result.map_err(|e| e.to_string())?;
                #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                log::info!("preload_contention leokani_synthesis_end sentence={}", sentence);
                if !worker_alive.load(Ordering::Acquire)
                    || voice_key(Voice::Leokani, &paths).ok().as_ref() != Some(voice.as_ref()) { return Ok(schedule::Outcome::Unavailable); }
                let mut words = result.words.unwrap_or_default().into_iter().map(|word| Some(TimedWord { chapter,
                    start: word.samples.start as u64, end: word.samples.end as u64,
                    source: item.source_offset.checked_add(word.source_bytes.start)?..item.source_offset.checked_add(word.source_bytes.end)?,
                    timing_source: crate::highlight_transition::TimingSource::Model,
                })).collect::<Option<Vec<_>>>().ok_or("Source offset overflow")?;
                let valid = crate::cache_timings::valid(item.text, item.source_offset, result.pcm.len(),
                    words.iter().map(|word| (word.source.clone(), word.start, word.end)));
                if !valid { words.clear(); }
                let warning = leokani_warning::message(false, result.incomplete || !valid);
                Ok(cache_outcome(cache_sentence(generation, key, rate, &result.pcm, &words, item.text, item.source_offset, &worker_alive, Some(cache_focus), warning, cache_disk.as_ref())))
            })() };
            drop(guard);
            let outcome = match retained {
                Ok(outcome) => outcome,
                Err(error) => {
                    log::warn!("Chapter preload could not prepare sentence {}: {error}", sentence + 1);
                    schedule::Outcome::Unavailable
                }
            };
            #[cfg(feature = "diagnostic-preload-retry")]
            if let Some(ticket) = ticket {
                log::info!("retry_probe outcome chapter={chapter} sentence={sentence} attempt={} result={outcome:?}", ticket.attempt);
            }
            #[cfg(feature = "diagnostic-small-preload-cache")]
            log::info!("preload_test_outcome chapter={} sentence={} outcome={outcome:?}", chapter, sentence);
            if speculative {
                if matches!(outcome, schedule::Outcome::Retained | schedule::Outcome::Saved) {
                    log::info!("Prepared upcoming chapter={chapter} sentence={sentence}");
                } else if outcome != schedule::Outcome::Unavailable {
                    // Leave later sentences for the normal playback worker if
                    // the upcoming prefix could not be prepared in order. A
                    // sentence that cannot be spoken is passed over once.
                    following = None;
                }
            }
            if ticket.is_some() && matches!(outcome, schedule::Outcome::Retained | schedule::Outcome::Saved) {
                if let Ok(mut completed) = worker_completed.lock() { completed.insert(sentence); }
            }
            if let (Some(ticket), Ok(mut state)) = (ticket, worker_state.lock()) {
                if state.finish(ticket, outcome) && outcome == schedule::Outcome::Retained {
                    // Repair evicted audio in the protected window. Farther
                    // eviction revokes readiness without restarting the pass.
                    if let Ok(cache) = SENTENCE_CACHE.lock() {
                        let retained = crate::sentence_cache::retained_locations(&cache, &book, &voice, |input| match input {
                            SentenceCacheInput::Leokani { speed_percent, .. } => *speed_percent == speed,
                            SentenceCacheInput::Phonon { aligner } => worker_alignment.as_ref() == aligner.as_ref(),
                            SentenceCacheInput::Waveform { speed_percent, aligner } => *speed_percent == speed && worker_alignment.as_ref() == aligner.as_ref(),
                            #[cfg(feature = "experimental-sky")]
                            SentenceCacheInput::Sky { speed_percent, aligner } => crate::sky_cache_policy::matches(speed, Some(worker_alignment.as_ref()), *speed_percent, aligner.as_ref()),
                        }).into_iter().filter_map(|(c, sentence)| (c == chapter).then_some(sentence)).collect();
                        let protected_end = state.focus().saturating_add(crate::sentence_cache::PRELOAD_PROTECTED_SENTENCES);
                        state.reconcile_retained(&retained, protected_end);
                    }
                }
            }
            #[cfg(narrator_fast_cached_start)]
            if worker_retirement.retired() {
                log::info!("early_cache retirement_finished sentence={sentence}");
                worker_alive.store(false, Ordering::Release);
                break;
            }
            // Give playback a chance to acquire the voice lock between jobs.
            // Retry backoff can be interrupted by cancellation or replanning.
            if matches!(outcome, schedule::Outcome::Retry | schedule::Outcome::RetryAlignment) {
                if !retry::wait(&wake_rx, &worker_alive, Duration::from_millis(200)) { break; }
            } else {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }).map_err(|e| e.to_string())?;
    Ok(Handle { alive, leokani_run, state, cache_focus, fast_playback, completed, saved_audio, done, unexpected, book, voice, alignment, chapter, speed, missing_pronunciation, missing_word_timing, alignment_load_failed, voice_loading, wake, activation,
        #[cfg(narrator_fast_cached_start)]
        retirement,
        #[cfg(feature = "reader-preload-alignment-handoff")]
        alignment_phase,
        #[cfg(feature = "reader-preload-alignment-handoff")]
        leokani_preparation_phase,
        #[cfg(feature = "experimental-long-preload-interrupt")]
        long_preparation,
        #[cfg(all(feature = "reader-preload-alignment-handoff", feature = "experimental-sky"))]
        sky_preparation_phase,
        worker: Some(worker) })
}
