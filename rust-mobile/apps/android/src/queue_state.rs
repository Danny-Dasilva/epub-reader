//! A playback session's currently preparing and output-handoff sentences.
//! Registration happens before a potentially blocking send to prevent a
//! consumer from delivering before the producer can register the sentence.
//! Thus a registered sentence can still be entering the handoff; it can also
//! be partly submitted and is not a guarantee of uninterrupted playback.
use std::{collections::{BTreeMap, BTreeSet}, ops::Range};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparationPhase { Speech, WordTiming }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preparation {
    pub key: (usize, usize),
    pub phase: PreparationPhase,
}

/// The remaining part of the current chapter in the live SpeechCursor. The
/// producer has not synthesized these sentences; the PCM handoff may block it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub chapter: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueueState {
    pub preparing: Option<Preparation>,
    pub queued: BTreeMap<(usize, usize), usize>,
    /// Complete sentences with PCM entering or waiting for the output handoff.
    /// A stream joins this set only after all its chunks have been accepted.
    pub whole_queued: BTreeSet<(usize, usize)>,
    /// Complete handoff sentences with nonempty timings and no timing warning.
    pub timed_queued: BTreeSet<(usize, usize)>,
    /// Complete handoff sentences whose word times all came from alignment.
    pub aligned_queued: BTreeSet<(usize, usize)>,
    pub waiting: Option<Waiting>,
    /// A handoff failed or discarded a chunk belonging to this sentence.
    abandoned: BTreeSet<(usize, usize)>,
    /// Complete sentences prepared in this playback session, independent of
    /// whether their PCM is still queued or retained in cache.
    prepared: BTreeMap<usize, ChapterPrepared>,
    /// Sentences that failed and have a short silence in their place. They
    /// can be passed and completed, but never count as ready speech.
    pub unspoken: BTreeSet<(usize, usize)>,
}

/// Audio history scoped to the viewed chapter and voice configuration.
#[derive(Default)]
pub struct AlignmentHistory {
    chapter: Option<usize>,
    bits: Vec<u64>,
    prepared: Vec<u64>,
    played: PlayedSentences,
    revision: u64,
}

/// Compact playback history independent of the reader's bounded highlight set.
#[derive(Clone, Default)]
pub struct PlayedSentences(Vec<u64>);

impl PlayedSentences {
    pub fn mark(&mut self, sentence: usize) { ChapterPrepared::mark(&mut self.0, sentence); }

    fn merge(&mut self, source: &Self, end: usize) -> bool {
        let words = source.0.len().min(end.div_ceil(u64::BITS as usize));
        if self.0.len() < words { self.0.resize(words, 0); }
        let mut changed = false;
        for (index, (target, source)) in self.0.iter_mut().zip(&source.0).take(words).enumerate() {
            let remaining = end - index * u64::BITS as usize;
            let mask = if remaining >= u64::BITS as usize { u64::MAX } else { (1u64 << remaining) - 1 };
            let combined = *target | (source & mask);
            changed |= combined != *target;
            *target = combined;
        }
        changed
    }
}

impl AlignmentHistory {
    pub fn clear(&mut self) {
        self.chapter = None;
        self.bits.clear();
        self.prepared.clear();
        self.played.0.clear();
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn revision(&self) -> u64 { self.revision }
    pub fn observe(&mut self, chapter: usize, total: usize, queue: &QueueState,
        retained_aligned: &BTreeSet<(usize, usize)>) {
        if self.chapter != Some(chapter) {
            self.chapter = Some(chapter);
            self.bits.clear();
            self.prepared.clear();
            self.played.0.clear();
            self.revision = self.revision.wrapping_add(1);
        }
        if let Some(state) = queue.prepared.get(&chapter) {
            let words = total / 64 + usize::from(total % 64 != 0);
            if self.bits.len() < words.min(state.aligned.len()) {
                self.bits.resize(words.min(state.aligned.len()), 0);
            }
            for (index, word) in state.aligned.iter().take(words).enumerate() {
                let remaining = total.saturating_sub(index * 64);
                let mask = if remaining >= 64 { u64::MAX } else { (1u64 << remaining) - 1 };
                self.bits[index] |= word & mask;
            }
            if self.prepared.len() < words.min(state.complete.len()) {
                self.prepared.resize(words.min(state.complete.len()), 0);
            }
            for (index, word) in state.complete.iter().take(words).enumerate() {
                let remaining = total.saturating_sub(index * 64);
                let mask = if remaining >= 64 { u64::MAX } else { (1u64 << remaining) - 1 };
                self.prepared[index] |= word & mask;
            }
        }
        for (_, sentence) in retained_aligned.range((chapter, 0)..(chapter, total)) {
            ChapterPrepared::mark(&mut self.bits, *sentence);
        }
    }
    pub fn count(&self, chapter: usize, total: usize) -> usize {
        if self.chapter == Some(chapter) { ChapterPrepared::count_before(&self.bits, total) } else { 0 }
    }
    pub fn counts_in_range(&self, chapter: usize, start: usize, end: usize) -> (usize, usize) {
        if self.chapter != Some(chapter) { return (0, 0); }
        (ChapterPrepared::count_range(&self.prepared, start, end),
         ChapterPrepared::count_range(&self.bits, start, end))
    }

    pub fn is_aligned(&self, chapter: usize, sentence: usize) -> bool {
        self.chapter == Some(chapter) && ChapterPrepared::contains(&self.bits, sentence)
    }

    pub fn observe_played(&mut self, chapter: usize, total: usize, played: &PlayedSentences) -> bool {
        self.chapter == Some(chapter) && self.played.merge(played, total)
    }

    /// The original TTS statistic counts ready, playing and played sentences
    /// by identity. A jumped-over or evicted sentence contributes only if it
    /// has another qualifying state.
    pub fn tts_count(
        &self, chapter: usize, range: Range<usize>, current: Option<usize>,
        retained: &BTreeSet<(usize, usize)>, saved: &BTreeSet<(usize, usize)>,
        playback: Option<(&QueueState, &BTreeSet<(usize, usize)>)>,
    ) -> usize {
        if range.is_empty() { return 0; }
        let played = if self.chapter == Some(chapter) { self.played.0.as_slice() } else { &[] };
        let has_played = |sentence| ChapterPrepared::contains(played, sentence);
        let before_ready = |&(_, sentence): &(usize, usize)| has_played(sentence) || current == Some(sentence);
        let heard = ChapterPrepared::count_range(played, range.start, range.end)
            + usize::from(current.is_some_and(|sentence| range.contains(&sentence) && !has_played(sentence)));
        let ready = if let Some((queue, submitted)) = playback {
            queue.count_ready_excluding(chapter, range.clone(), retained, submitted, before_ready)
        } else {
            retained.range((chapter, range.start)..(chapter, range.end))
                .filter(|key| !before_ready(key)).count()
        };
        let disk_only = saved.range((chapter, range.start)..(chapter, range.end)).filter(|key| {
            !before_ready(key) && !retained.contains(key)
                && !playback.is_some_and(|(queue, submitted)| queue.fully_buffered(key, submitted))
        }).count();
        heard + ready + disk_only
    }
    /// Coalesce preparation history without visiting each sentence.
    pub fn prepared_ranges(&self, chapter: usize, start: usize, end: usize) -> Vec<std::ops::Range<usize>> {
        if self.chapter != Some(chapter) || start >= end { return Vec::new(); }
        let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
        let word_bits = u64::BITS as usize;
        for (index, &word) in self.prepared.iter().enumerate().take(end.div_ceil(word_bits)).skip(start / word_bits) {
            let offset = index * word_bits;
            let mut remaining = word;
            while remaining != 0 {
                let first = remaining.trailing_zeros();
                let past_last = first + (remaining >> first).trailing_ones();
                remaining &= u64::MAX.checked_shl(past_last).unwrap_or(0);
                let lo = (offset + first as usize).max(start);
                let hi = offset.saturating_add(past_last as usize).min(end);
                if lo >= hi { continue; }
                if let Some(last) = ranges.last_mut().filter(|last| last.end == lo) {
                    last.end = hi;
                } else {
                    ranges.push(lo..hi);
                }
            }
        }
        ranges
    }
    /// Merge observed retained and played sentences without implying they are
    /// still cached. Call after observe, which establishes the chapter fence.
    pub fn observe_prepared(&mut self, chapter: usize, total: usize, locations: &BTreeSet<(usize, usize)>) {
        if self.chapter != Some(chapter) { return; }
        for (_, sentence) in locations.range((chapter, 0)..(chapter, total)) {
            ChapterPrepared::mark(&mut self.prepared, *sentence);
        }
    }
    pub fn prepared_count(&self, chapter: usize, total: usize) -> usize {
        if self.chapter == Some(chapter) { ChapterPrepared::count_before(&self.prepared, total) } else { 0 }
    }
    pub fn observe_prepared_if_current(&mut self, revision: u64, chapter: usize, total: usize,
        sentences: &BTreeSet<usize>) -> bool {
        if self.revision != revision || self.chapter != Some(chapter) { return false; }
        let before = self.prepared_count(chapter, total);
        for &sentence in sentences.range(..total) { ChapterPrepared::mark(&mut self.prepared, sentence); }
        self.prepared_count(chapter, total) != before
    }
    /// Merge a finished session only while its chapter and reset generation
    /// still match. The caller also checks the book allocation identity.
    pub fn observe_if_current(&mut self, revision: u64, chapter: usize, total: usize, queue: &QueueState) -> bool {
        if self.revision != revision || self.chapter != Some(chapter) { return false; }
        let before = (self.count(chapter, total), self.prepared_count(chapter, total));
        self.observe(chapter, total, queue, &BTreeSet::new());
        (self.count(chapter, total), self.prepared_count(chapter, total)) != before
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ChapterPrepared { complete: Vec<u64>, timed: Vec<u64>, aligned: Vec<u64> }

impl ChapterPrepared {
    fn mark(bits: &mut Vec<u64>, sentence: usize) {
        let word = sentence / u64::BITS as usize;
        if bits.len() <= word { bits.resize(word + 1, 0); }
        bits[word] |= 1u64 << (sentence % u64::BITS as usize);
    }
    fn count(bits: &[u64]) -> usize { bits.iter().map(|word| word.count_ones() as usize).sum() }
    fn count_before(bits: &[u64], end: usize) -> usize {
        let complete_words = end / u64::BITS as usize;
        let remainder = end % u64::BITS as usize;
        let complete = bits.iter().take(complete_words).map(|word| word.count_ones() as usize).sum::<usize>();
        complete + if remainder == 0 { 0 } else {
            bits.get(complete_words).map_or(0, |word| (word & ((1u64 << remainder) - 1)).count_ones() as usize)
        }
    }
    fn count_range(bits: &[u64], start: usize, end: usize) -> usize {
        Self::count_before(bits, end).saturating_sub(Self::count_before(bits, start.min(end)))
    }
    fn contains(bits: &[u64], sentence: usize) -> bool {
        bits.get(sentence / u64::BITS as usize).is_some_and(|word| word & (1u64 << (sentence % u64::BITS as usize)) != 0)
    }
}
impl QueueState {
    /// Chapter coverage from completed session work, retained audio, or
    /// completed playback. Overlapping sentences are counted once.
    /// Retained entries can be evicted and are not a guarantee of a cache hit.
    pub fn coverage_counts(&self, chapter: usize, total: usize,
        retained: &BTreeSet<(usize, usize)>, retained_aligned: &BTreeSet<(usize, usize)>,
        played: &BTreeSet<(usize, usize)>) -> (usize, usize) {
        let state = self.prepared.get(&chapter);
        let prepared = state.map_or(0, |p| ChapterPrepared::count_before(&p.complete, total));
        let aligned = state.map_or(0, |p| ChapterPrepared::count_before(&p.aligned, total));
        let additional = retained.range((chapter, 0)..(chapter, total)).filter(|(_, sentence)|
            !state.is_some_and(|p| ChapterPrepared::contains(&p.complete, *sentence))).count();
        let additional_aligned = retained_aligned.range((chapter, 0)..(chapter, total)).filter(|(_, sentence)|
            !state.is_some_and(|p| ChapterPrepared::contains(&p.aligned, *sentence))).count();
        let additional_played = played.range((chapter, 0)..(chapter, total)).filter(|key| {
            !retained.contains(key) && !state.is_some_and(|p| ChapterPrepared::contains(&p.complete, key.1))
        }).count();
        (prepared + additional + additional_played, aligned + additional_aligned)
    }
    /// Distinct completed and word-timed sentences for a chapter in this
    /// session. Word timing can come from a voice model, not necessarily ASR.
    pub fn prepared_counts(&self, chapter: usize) -> (usize, usize) {
        self.prepared.get(&chapter).map_or((0, 0), |p| (ChapterPrepared::count(&p.complete), ChapterPrepared::count(&p.timed)))
    }
    /// Complete sentences in this session with forced-alignment timing.
    /// Model timestamps are word-timed but are not counted as alignment.
    pub fn alignment_count(&self, chapter: usize) -> usize {
        self.prepared.get(&chapter).map_or(0, |p| ChapterPrepared::count(&p.aligned))
    }
    /// Complete, word-timed and aligned session work in a sentence range.
    pub fn prepared_counts_in_range(&self, chapter: usize, start: usize, end: usize) -> (usize, usize, usize) {
        self.prepared.get(&chapter).map_or((0, 0, 0), |p| (
            ChapterPrepared::count_range(&p.complete, start, end),
            ChapterPrepared::count_range(&p.timed, start, end),
            ChapterPrepared::count_range(&p.aligned, start, end)))
    }
    /// A complete synthesis with no outstanding or discarded handoff chunks.
    /// Output submission and the playback position must also be checked.
    pub fn completion_eligible(&self, key: (usize, usize)) -> bool {
        !self.abandoned.contains(&key) && !self.queued.contains_key(&key)
            && (self.unspoken.contains(&key)
                || self.prepared.get(&key.0).is_some_and(|p| ChapterPrepared::contains(&p.complete, key.1)))
    }
    /// Count complete audio at or beyond the selection. Handoff, cache, and
    /// player inventories can contain the same sentence.
    pub fn ready_in_range(
        &self, chapter: usize, start: usize, end: usize,
        retained: &BTreeSet<(usize, usize)>, submitted: &BTreeSet<(usize, usize)>,
    ) -> usize {
        self.count_ready_excluding(chapter, start..end, retained, submitted, |_| false)
    }

    fn complete_handoff(&self, key: &(usize, usize)) -> bool {
        self.whole_queued.contains(key) && !self.abandoned.contains(key)
    }

    pub fn fully_buffered(&self, key: &(usize, usize), fully_submitted: &BTreeSet<(usize, usize)>) -> bool {
        !self.unspoken.contains(key) && (fully_submitted.contains(key) || self.complete_handoff(key))
    }

    /// Count distinct fully queued sentences and partly submitted sentences.
    /// A complete sentence can span both the handoff and AudioTrack.
    pub fn buffered_counts(
        &self, chapter: usize, range: Range<usize>,
        submitted: &BTreeSet<(usize, usize)>, fully_submitted: &BTreeSet<(usize, usize)>,
    ) -> (usize, usize) {
        if range.is_empty() { return (0, 0); }
        let range = (chapter, range.start)..(chapter, range.end);
        let complete = self.whole_queued.range(range.clone()).filter(|key| !self.abandoned.contains(key)).count()
            + fully_submitted.range(range.clone())
                .filter(|key| !self.complete_handoff(key) && !self.unspoken.contains(key)).count();
        let partial = submitted.range(range)
            .filter(|key| !self.fully_buffered(key, fully_submitted) && !self.unspoken.contains(key)).count();
        (complete, partial)
    }

    fn count_ready_excluding(
        &self, chapter: usize, range: Range<usize>,
        retained: &BTreeSet<(usize, usize)>, submitted: &BTreeSet<(usize, usize)>,
        exclude: impl Fn(&(usize, usize)) -> bool,
    ) -> usize {
        if range.is_empty() { return 0; }
        let range = (chapter, range.start)..(chapter, range.end);
        retained.range(range.clone()).filter(|key| !exclude(key)).count()
            + self.whole_queued.range(range.clone())
                .filter(|key| !self.abandoned.contains(key) && !retained.contains(key) && !exclude(key)).count()
            + submitted.range(range)
                .filter(|key| !self.complete_handoff(key) && !self.unspoken.contains(key)
                    && !retained.contains(key) && !exclude(key)).count()
    }
    pub fn abandon(&mut self, key: (usize, usize)) { self.abandoned.insert(key); }
    /// Called only when a full sentence has been synthesized and accepted.
    pub fn mark_prepared(&mut self, key: (usize, usize), has_timing: bool, aligned: bool) {
        // Streamed sentences can remain marked as preparing after their last
        // chunk enters the handoff. Retire only this sentence: a delayed
        // completion must never clear a different sentence's active state.
        if self.preparing.is_some_and(|preparation| preparation.key == key) {
            self.preparing = None;
        }
        // A stream can span several handoff items and may have already sent
        // its first chunks to AudioTrack. Its outstanding tail is fully
        // queued as soon as the handoff has accepted the last chunk.
        if self.queued.contains_key(&key) && !self.abandoned.contains(&key) {
            self.whole_queued.insert(key);
            if has_timing { self.timed_queued.insert(key); }
            if has_timing && aligned { self.aligned_queued.insert(key); }
        }
        let chapter = self.prepared.entry(key.0).or_default();
        ChapterPrepared::mark(&mut chapter.complete, key.1);
        if has_timing { ChapterPrepared::mark(&mut chapter.timed, key.1); }
        if has_timing && aligned { ChapterPrepared::mark(&mut chapter.aligned, key.1); }
    }
    pub fn plan_from(&mut self, key: (usize, usize), chapter_len: usize) {
        let start = key.1.min(chapter_len);
        self.waiting = (start < chapter_len).then_some(Waiting { chapter: key.0, start, end: chapter_len });
    }
    pub fn plan_after(&mut self, key: (usize, usize), chapter_len: usize) {
        self.plan_from((key.0, key.1.saturating_add(1)), chapter_len);
    }
    pub fn preparing(&mut self, key: (usize, usize)) {
        self.preparing = Some(Preparation { key, phase: PreparationPhase::Speech });
    }
    pub fn word_timing(&mut self, key: (usize, usize)) {
        if self.preparing.is_some_and(|preparation| preparation.key == key) {
            self.preparing = Some(Preparation { key, phase: PreparationPhase::WordTiming });
        }
    }
    pub fn clear_preparing(&mut self) { self.preparing = None; self.waiting = None; }
    pub fn queueing(&mut self, key: (usize, usize)) {
        // A streamed chunk can block in the handoff while synthesis of this
        // same sentence is still in progress. Completion, failure, or a new
        // sentence owns the preparation state, not the first queued chunk.
        *self.queued.entry(key).or_default() += 1;
    }
    /// Call before queueing the silence that replaces a failed sentence. Its
    /// first chunks may already be queued as speech.
    pub fn mark_unspoken(&mut self, key: (usize, usize)) {
        if self.preparing.is_some_and(|preparation| preparation.key == key) { self.preparing = None; }
        self.unspoken.insert(key);
    }
    pub fn queueing_whole(&mut self, key: (usize, usize), has_timing: bool, aligned: bool) {
        self.queueing(key);
        self.mark_prepared(key, has_timing, aligned);
    }
    pub fn delivered(&mut self, key: (usize, usize)) {
        if let Some(count) = self.queued.get_mut(&key) {
            *count -= 1;
            if *count == 0 {
                self.queued.remove(&key);
                self.whole_queued.remove(&key);
                self.timed_queued.remove(&key);
                self.aligned_queued.remove(&key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_unspoken_sentence_can_complete_but_is_never_ready_speech() {
        let mut queue = QueueState::default();
        let empty = BTreeSet::new();
        let key = (0, 2);
        queue.plan_after(key, 6);
        queue.preparing(key);
        queue.mark_unspoken(key);
        queue.queueing(key);
        assert_eq!(queue.preparing, None);
        assert!(!queue.completion_eligible(key), "its silence is still queued");
        assert_eq!(queue.ready_in_range(0, 0, 6, &empty, &empty), 0);
        queue.delivered(key);
        assert!(queue.completion_eligible(key));
        // The silence has reached the player together with a spoken sentence.
        queue.mark_prepared((0, 1), true, false);
        let submitted = BTreeSet::from([(0, 1), key]);
        assert!(!queue.fully_buffered(&key, &submitted));
        assert_eq!(queue.ready_in_range(0, 0, 6, &empty, &submitted), 1);
        assert_eq!(queue.buffered_counts(0, 0..6, &submitted, &submitted), (1, 0));
        assert_eq!(queue.prepared_counts(0), (1, 1));
        let mut history = AlignmentHistory::default();
        history.observe(0, 6, &queue, &empty);
        assert_eq!(history.prepared_ranges(0, 0, 6), [1..2]);
    }
    #[test]
    fn an_unspoken_sentence_dropped_at_the_handoff_is_not_complete() {
        let mut queue = QueueState::default();
        queue.mark_unspoken((0, 2));
        queue.queueing((0, 2));
        queue.abandon((0, 2));
        queue.delivered((0, 2));
        assert!(!queue.completion_eligible((0, 2)));
    }
    #[test]
    fn a_late_failure_does_not_clear_another_sentence_in_preparation() {
        let mut queue = QueueState::default();
        queue.preparing((0, 3));
        queue.mark_unspoken((0, 2));
        assert_eq!(queue.preparing.map(|item| item.key), Some((0, 3)));
    }
    #[test]
    fn alignment_history_survives_sessions_and_cache_eviction_but_not_reset_or_chapter_change() {
        let mut h = AlignmentHistory::default();
        let mut q = QueueState::default();
        q.mark_prepared((0, 2), true, true);
        q.mark_prepared((0, 3), true, false);
        let cached = BTreeSet::from([(0, 2), (0, 5), (0, 70), (1, 1)]);
        h.observe(0, 6, &q, &cached);
        let revision = h.revision();
        assert_eq!(h.count(0, 6), 2);
        h.observe(0, 6, &QueueState::default(), &BTreeSet::new());
        assert_eq!(h.revision(), revision);
        assert_eq!(h.count(0, 6), 2);
        assert_eq!(h.count(0, 4), 1);
        h.observe(1, 2, &QueueState::default(), &cached);
        assert_ne!(h.revision(), revision);
        assert_eq!(h.count(0, 6), 0);
        assert_eq!(h.count(1, 2), 1);
        let revision = h.revision();
        h.clear();
        assert_ne!(h.revision(), revision);
        assert_eq!(h.count(1, 2), 0);
    }
    #[test]
    fn late_alignment_is_merged_only_into_its_original_history() {
        let mut h = AlignmentHistory::default();
        h.observe(0, 10, &QueueState::default(), &BTreeSet::new());
        let revision = h.revision();
        let mut late = QueueState::default();
        late.mark_prepared((0, 2), true, true);
        assert!(h.observe_if_current(revision, 0, 10, &late));
        assert!(!h.observe_if_current(revision, 0, 10, &late));
        h.clear();
        h.observe(0, 10, &QueueState::default(), &BTreeSet::new());
        assert!(!h.observe_if_current(revision, 0, 10, &late));
        assert_eq!(h.count(0, 10), 0);
        let revision = h.revision();
        h.observe(1, 10, &QueueState::default(), &BTreeSet::new());
        assert!(!h.observe_if_current(revision, 0, 10, &late));
        assert_eq!(h.count(1, 10), 0);
    }
    #[test]
    fn prepared_ranges_join_word_boundaries_and_clip_to_the_chapter_window() {
        let mut history = AlignmentHistory::default();
        let queue = QueueState::default();
        history.observe(0, 192, &queue, &BTreeSet::new());
        let prepared = (1..5).chain(60..137).chain(159..161).collect();
        history.observe_prepared_if_current(history.revision(), 0, 192, &prepared);
        assert_eq!(history.prepared_ranges(0, 3, 160), vec![3..5, 60..137, 159..160]);
        assert_eq!(history.prepared_ranges(0, 72, 95), vec![72..95]);
        assert!(history.prepared_ranges(1, 0, 192).is_empty());
    }

    #[test]
    fn chapter_prepared_history_survives_eviction_seeks_and_late_completion() {
        let mut history = AlignmentHistory::default();
        let mut first = QueueState::default();
        first.mark_prepared((0, 1), false, false);
        first.mark_prepared((0, 65), true, true);
        history.observe(0, 70, &first, &BTreeSet::new());
        history.observe_prepared(0, 70, &BTreeSet::from([(0, 1), (0, 2), (1, 3), (0, 70)]));
        let revision = history.revision();
        history.observe(0, 70, &QueueState::default(), &BTreeSet::new());
        assert_eq!(history.prepared_count(0, 70), 3);
        assert_eq!(history.prepared_count(0, 65), 2);
        let mut late = QueueState::default();
        late.mark_prepared((0, 3), false, false);
        assert!(history.observe_if_current(revision, 0, 70, &late));
        assert_eq!(history.prepared_count(0, 70), 4);
        assert!(history.observe_prepared_if_current(revision, 0, 70, &BTreeSet::from([4, 70])));
        assert_eq!(history.prepared_count(0, 70), 5);
        assert!(!history.observe_prepared_if_current(revision, 1, 70, &BTreeSet::from([5])));
        history.clear();
        history.observe(0, 70, &QueueState::default(), &BTreeSet::new());
        assert!(!history.observe_if_current(revision, 0, 70, &late));
        assert!(!history.observe_prepared_if_current(revision, 0, 70, &BTreeSet::from([5])));
        assert_eq!(history.prepared_count(0, 70), 0);
        history.observe_prepared(1, 70, &BTreeSet::from([(1, 3)]));
        assert_eq!(history.prepared_count(0, 70), 0);
    }
    #[test]
    fn timeline_counts_exclude_skipped_heading_and_out_of_range_sentences() {
        let mut queue = QueueState::default();
        queue.mark_prepared((0, 0), true, true);
        queue.mark_prepared((0, 1), true, false);
        queue.mark_prepared((0, 65), true, true);
        queue.mark_prepared((1, 1), true, true);
        let mut history = AlignmentHistory::default();
        history.observe(0, 66, &queue, &BTreeSet::new());
        assert_eq!(queue.prepared_counts_in_range(0, 1, 66), (2, 2, 1));
        assert_eq!(history.counts_in_range(0, 1, 66), (2, 1));
        assert_eq!(queue.prepared_counts_in_range(0, 1, 65), (1, 1, 0));
        assert_eq!(history.counts_in_range(0, 1, 65), (1, 0));
        assert_eq!(queue.prepared_counts_in_range(0, 66, 1), (0, 0, 0));
        assert_eq!(history.counts_in_range(1, 0, 66), (0, 0));
    }
    #[test]
    fn coverage_unions_session_and_retained_without_counting_other_chapters() {
        let mut q = QueueState::default();
        q.mark_prepared((1, 1), true, true);
        q.mark_prepared((1, 65), true, false);
        q.mark_prepared((1, 100), true, true);
        q.mark_prepared((2, 1), true, true);
        let retained = BTreeSet::from([(1, 1), (1, 2), (1, 65), (1, 99), (2, 0)]);
        let aligned = BTreeSet::from([(1, 1), (1, 2), (1, 99), (2, 0)]);
        let played = BTreeSet::from([(1, 1), (1, 2), (1, 3), (1, 100), (2, 1)]);
        assert_eq!(q.coverage_counts(1, 66, &retained, &aligned, &played), (4, 2));
        assert_eq!(q.coverage_counts(1, 1, &retained, &aligned, &played), (0, 0));
        assert_eq!(q.coverage_counts(2, 2, &retained, &aligned, &played), (2, 2));
        assert_eq!(q.coverage_counts(3, 0, &retained, &aligned, &played), (0, 0));
        // A new playback session does not erase already played chapter coverage.
        assert_eq!(QueueState::default().coverage_counts(1, 66, &BTreeSet::new(), &BTreeSet::new(), &played), (3, 0));
    }

    #[test]
    fn readiness_counts_only_distinct_complete_audio_in_the_selected_range() {
        let mut queue = QueueState::default();
        queue.queueing_whole((1, 2), true, false);
        queue.queueing_whole((1, 3), true, false);
        queue.queueing_whole((1, 4), true, false);
        queue.abandon((1, 4));
        queue.queueing((1, 5)); // Incomplete streamed audio.
        queue.mark_prepared((1, 6), true, false); // Past preparation, since evicted.
        let retained = BTreeSet::from([(1, 1), (1, 2), (2, 0)]);
        let submitted = BTreeSet::from([(1, 3), (1, 7), (2, 1)]);
        assert_eq!(queue.ready_in_range(1, 2, 8, &retained, &submitted), 3);
        assert_eq!(queue.ready_in_range(1, 4, 7, &retained, &submitted), 0);
        assert_eq!(queue.ready_in_range(1, 8, 8, &retained, &submitted), 0);
    }

    #[test]
    fn tts_coverage_counts_played_active_and_ready_once_and_drops_evicted_audio() {
        let mut queue = QueueState::default();
        queue.queueing_whole((2, 3), true, false);
        queue.queueing_whole((2, 4), true, false);
        queue.queueing((2, 5));
        queue.mark_prepared((2, 6), true, false);
        let mut history = AlignmentHistory::default();
        history.observe(2, 8, &queue, &BTreeSet::new());
        let mut played = PlayedSentences::default();
        for sentence in [0, 1, 3, 8, 65] { played.mark(sentence); }
        assert!(history.observe_played(2, 8, &played));
        assert!(!history.observe_played(2, 8, &played));
        let mut retained = BTreeSet::from([(2, 1), (2, 2), (2, 3), (3, 7)]);
        let submitted = BTreeSet::from([(2, 4), (2, 7)]);
        let mut saved = BTreeSet::from([(2, 1), (2, 2), (2, 3), (2, 4), (2, 5), (2, 6), (2, 7), (3, 6)]);
        assert_eq!(history.tts_count(2, 1..8, Some(5), &retained, &saved, Some((&queue, &submitted))), 7);
        retained.remove(&(2, 2));
        assert_eq!(history.tts_count(2, 1..8, Some(5), &retained, &saved, Some((&queue, &submitted))), 7);
        saved.remove(&(2, 2));
        saved.remove(&(2, 6));
        assert_eq!(history.tts_count(2, 1..8, Some(5), &retained, &saved, Some((&queue, &submitted))), 5);
        let none = BTreeSet::new();
        assert_eq!(history.tts_count(2, 1..8, None, &none, &none, None), 2);
        assert_eq!(history.tts_count(2, 1..66, None, &none, &none, None), 2);
        assert_eq!(history.tts_count(2, 1..8, Some(1), &retained, &none, None), 2);
        assert_eq!(history.tts_count(2, 8..8, Some(1), &retained, &none, None), 0);
        history.observe(3, 8, &queue, &BTreeSet::new());
        assert!(!history.observe_played(2, 8, &played));
        assert_eq!(history.tts_count(2, 1..8, None, &none, &none, None), 0);
        history.clear();
        assert!(!history.observe_played(3, 8, &played));
    }
    #[test]
    fn tracks_overlapping_preparation_and_output_and_clears_by_identity() {
        let mut q = QueueState::default();
        q.preparing((2, 3)); q.queueing((2, 3)); q.preparing((2, 4));
        assert_eq!(q.preparing.map(|p| p.key), Some((2, 4)));
        assert!(q.queued.contains_key(&(2, 3)));
        q.delivered((2, 3));
        assert!(q.queued.is_empty());
        assert_eq!(q.preparing.map(|p| p.key), Some((2, 4)));
        q.queueing((2, 4)); q.queueing((2, 4)); q.delivered((2, 4));
        assert!(q.queued.contains_key(&(2, 4)));
        q.delivered((2, 4));
        q.clear_preparing();
        assert_eq!(q, QueueState::default());
    }

    #[test]
    fn timing_and_cleanup_are_bound_to_current_preparation() {
        let mut q = QueueState::default();
        q.preparing((1, 4));
        q.word_timing((1, 3));
        assert_eq!(q.preparing.unwrap().phase, PreparationPhase::Speech);
        q.word_timing((1, 4));
        assert_eq!(q.preparing.unwrap().phase, PreparationPhase::WordTiming);
        q.queueing((1, 3));
        assert_eq!(q.preparing.unwrap().key, (1, 4));
        q.clear_preparing();
        assert_eq!(q.preparing, None);
        assert!(q.queued.contains_key(&(1, 3)));
    }

    #[test]
    fn waiting_tracks_only_unstarted_remainder_and_ends_on_cleanup() {
        let mut q = QueueState::default();
        q.plan_from((4, 1), 5);
        assert_eq!(q.waiting, Some(Waiting { chapter: 4, start: 1, end: 5 }));
        q.plan_after((4, 1), 5);
        assert_eq!(q.waiting, Some(Waiting { chapter: 4, start: 2, end: 5 }));
        q.plan_after((4, 3), 5);
        assert_eq!(q.waiting, Some(Waiting { chapter: 4, start: 4, end: 5 }));
        q.plan_after((4, 4), 5);
        assert_eq!(q.waiting, None);
        q.plan_after((6, usize::MAX), 3);
        assert_eq!(q.waiting, None);
        q.plan_after((8, 0), 3);
        q.clear_preparing();
        assert_eq!(q.waiting, None);
    }
    #[test]
    fn completed_sentences_are_distinct_from_queued_stream_chunks() {
        let mut q = QueueState::default();
        q.queueing((0, 1)); q.queueing((0, 1));
        q.queueing_whole((0, 2), true, false);
        q.queueing_whole((0, 3), false, false);
        assert_eq!(q.queued.len(), 3);
        assert_eq!(q.whole_queued, BTreeSet::from([(0, 2), (0, 3)]));
        assert_eq!(q.timed_queued, BTreeSet::from([(0, 2)]));
        q.delivered((0, 1));
        assert!(q.queued.contains_key(&(0, 1)));
        assert_eq!(q.whole_queued, BTreeSet::from([(0, 2), (0, 3)]));
        q.delivered((0, 2));
        assert_eq!(q.whole_queued, BTreeSet::from([(0, 3)]));
        assert!(q.timed_queued.is_empty());
        q.delivered((0, 3));
        q.delivered((0, 1));
        assert!(q.queued.is_empty());
        assert!(q.whole_queued.is_empty());
        assert!(q.timed_queued.is_empty());
        assert_eq!(q.prepared_counts(0), (2, 1));
    }

    #[test]
    fn live_counts_follow_complete_and_partial_audio_across_the_handoff() {
        let mut queue = QueueState::default();
        queue.queueing_whole((0, 1), false, false);
        queue.queueing_whole((0, 2), false, false);
        queue.queueing((0, 3));
        queue.queueing((0, 4));
        queue.queueing_whole((0, 5), false, false);
        queue.abandon((0, 5));
        queue.queueing_whole((1, 2), false, false);

        let submitted = BTreeSet::from([(0, 1), (0, 2), (0, 3), (0, 5), (1, 2)]);
        let complete = BTreeSet::from([(0, 1), (1, 2)]);
        assert_eq!(queue.buffered_counts(0, 1..6, &submitted, &complete), (2, 2));
        assert_eq!(queue.buffered_counts(0, 3..5, &submitted, &complete), (0, 1));

        queue.delivered((0, 1));
        assert_eq!(queue.buffered_counts(0, 1..6, &submitted, &complete), (2, 2));
        queue.delivered((0, 3));
        let complete = BTreeSet::from([(0, 1), (0, 3), (1, 2)]);
        assert_eq!(queue.buffered_counts(0, 1..6, &submitted, &complete), (3, 1));
    }

    #[test]
    fn aligned_handoff_requires_timing_and_lives_until_last_chunk_is_delivered() {
        let mut q = QueueState::default();
        q.queueing_whole((0, 1), true, false);
        q.queueing_whole((0, 2), false, true);
        q.queueing_whole((0, 3), true, true);
        q.queueing((0, 3));
        assert_eq!(q.aligned_queued, BTreeSet::from([(0, 3)]));
        q.delivered((0, 3));
        assert_eq!(q.aligned_queued, BTreeSet::from([(0, 3)]));
        q.delivered((0, 3));
        assert!(q.aligned_queued.is_empty());
        assert_eq!(q.timed_queued, BTreeSet::from([(0, 1)]));
    }

    #[test]
    fn session_preparation_counts_survive_delivery_and_deduplicate() {
        let mut q = QueueState::default();
        q.queueing((0, 0)); // A partial chunk is not a completed sentence.
        q.queueing_whole((0, 1), true, false);
        q.queueing_whole((0, 1), true, false);
        q.queueing_whole((0, 70), false, false);
        q.queueing_whole((1, 0), true, true);
        q.delivered((0, 1)); q.delivered((0, 1)); q.delivered((0, 70));
        assert_eq!(q.prepared_counts(0), (2, 1));
        assert_eq!(q.prepared_counts(1), (1, 1));
        assert_eq!(q.prepared_counts(2), (0, 0));
        q.queueing_whole((0, 70), true, true);
        assert_eq!(q.prepared_counts(0), (2, 2));
        assert_eq!(q.alignment_count(0), 1);
        assert_eq!(q.alignment_count(1), 1);
        assert_eq!(QueueState::default().prepared_counts(0), (0, 0));
    }
    #[test]
    fn stream_completion_and_alignment_are_distinct_from_partial_chunks() {
        let mut q = QueueState::default();
        q.queueing((2, 3));
        assert_eq!(q.prepared_counts(2), (0, 0));
        q.mark_prepared((2, 3), true, false);
        q.mark_prepared((2, 3), true, false);
        q.mark_prepared((2, 4), false, true); // no timing means no alignment
        q.mark_prepared((2, 5), true, true);
        assert_eq!(q.prepared_counts(2), (3, 2));
        assert_eq!(q.alignment_count(2), 1);
        assert_eq!(q.queued.len(), 1); // completion is not a claim of buffering
    }
    #[test]
    fn completed_stream_clears_only_its_own_preparing_state() {
        let mut q = QueueState::default();
        q.plan_after((2, 3), 8);
        q.preparing((2, 3));
        q.queueing((2, 3));
        assert_eq!(q.preparing.map(|p| p.key), Some((2, 3)));
        q.mark_prepared((2, 3), false, false);
        assert_eq!(q.preparing, None);
        assert_eq!(q.waiting, Some(Waiting { chapter: 2, start: 4, end: 8 }));
        assert!(q.queued.contains_key(&(2, 3)));
        assert_eq!(q.prepared_counts(2), (1, 0));

        q.preparing((2, 4));
        q.mark_prepared((2, 3), false, false);
        assert_eq!(q.preparing.map(|p| p.key), Some((2, 4)));
    }
    #[test]
    fn completion_requires_all_chunks_and_rejects_discarded_work() {
        let mut q = QueueState::default();
        let key = (1, 7);
        q.queueing(key);
        q.queueing(key);
        assert!(!q.completion_eligible(key)); // streaming not complete
        q.mark_prepared(key, true, false);
        assert!(!q.completion_eligible(key)); // handoff not complete
        q.delivered(key);
        assert!(!q.completion_eligible(key));
        q.delivered(key);
        assert!(q.completion_eligible(key));
        q.abandon(key);
        assert!(!q.completion_eligible(key));
        assert!(!q.completion_eligible((1, 8)));
    }

    #[test]
    fn completed_stream_is_fully_queued_until_its_last_chunk_is_delivered() {
        let mut queue = QueueState::default();
        let key = (0, 2);
        let submitted = BTreeSet::from([key]);
        let empty = BTreeSet::new();
        queue.preparing(key);
        queue.queueing(key);
        queue.queueing(key);
        queue.delivered(key);
        assert_eq!(queue.buffered_counts(0, 1..3, &submitted, &empty), (0, 1));
        assert_eq!(queue.ready_in_range(0, 1, 3, &empty, &empty), 0);

        queue.mark_prepared(key, true, false);
        assert_eq!(queue.buffered_counts(0, 1..3, &submitted, &empty), (1, 0));
        assert_eq!(queue.ready_in_range(0, 1, 3, &empty, &empty), 1);
        assert!(queue.timed_queued.contains(&key));
        assert!(!queue.completion_eligible(key));

        queue.abandon(key);
        queue.mark_prepared(key, true, false);
        assert_eq!(queue.ready_in_range(0, 1, 3, &empty, &empty), 0);
        queue.delivered(key);
        assert!(queue.whole_queued.is_empty());
        assert!(queue.timed_queued.is_empty());
        assert!(!queue.completion_eligible(key));
    }
}
