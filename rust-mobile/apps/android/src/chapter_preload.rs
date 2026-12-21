//! Chapter-scoped scheduling for an independent sentence preloader.
//!
//! This state does not synthesize or retain PCM. A worker must hold the
//! returned ticket through synthesis, admit audio to its bounded cache, and
//! report the actual admission result. Playback may prioritize a sentence;
//! replacing a chapter or invalidating settings fences in-flight results.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket { pub epoch: u64, pub attempt: u64, pub chapter: usize, pub sentence: usize }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status { pub waiting: usize, pub preparing: Option<usize>, pub unavailable: usize, pub cache_full: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Retained,
    Saved,
    Skipped,
    Unavailable,
    Oversized { frames: u64, rate: u32 },
    CacheFull,
    Retry,
    RetryAlignment,
}

#[derive(Debug, Default)]
pub struct ChapterPreload {
    epoch: u64,
    attempt: u64,
    chapter: Option<usize>,
    total: usize,
    cursor: usize,
    earlier_cursor: usize,
    focus: usize,
    urgent: Option<usize>,
    active: Option<Ticket>,
    active_before_replan: bool,
    // Attempts made ahead of the cursor, e.g. an urgent seek. These prevent
    // the normal sequential pass from synthesizing the same sentence twice.
    attempted_ahead: BTreeSet<usize>,
    ready: BTreeSet<usize>,
    unavailable: BTreeSet<usize>,
    oversized: BTreeMap<usize, (u64, u32)>,
    blocked: Option<usize>,
    waiting_for_alignment: bool,
}

impl ChapterPreload {
    /// Start a new identity supplied by the owner. The owner must call this
    /// for a new book even if the chapter number and length happen to match.
    pub fn replace(&mut self, chapter: usize, total: usize, start: usize) {
        self.epoch = self.epoch.wrapping_add(1);
        self.chapter = Some(chapter);
        self.total = total;
        self.cursor = start.min(total);
        self.earlier_cursor = 0;
        self.focus = self.cursor;
        self.urgent = None;
        self.active = None;
        self.active_before_replan = false;
        self.attempted_ahead.clear();
        self.ready.clear();
        self.unavailable.clear();
        self.oversized.clear();
        self.blocked = None;
        self.waiting_for_alignment = false;
    }

    pub fn cancel(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.chapter = None;
        self.total = 0;
        self.cursor = 0;
        self.earlier_cursor = 0;
        self.focus = 0;
        self.urgent = None;
        self.active = None;
        self.active_before_replan = false;
        self.attempted_ahead.clear();
        self.ready.clear();
        self.unavailable.clear();
        self.oversized.clear();
        self.blocked = None;
        self.waiting_for_alignment = false;
    }

    /// An urgent target is advisory: current inference cannot be preempted.
    /// The owner must cancel the old session when input identity changes.
    pub fn prioritize(&mut self, sentence: usize) {
        if self.chapter.is_some() && sentence < self.total && !self.ready.contains(&sentence)
            && !self.oversized.contains_key(&sentence)
            && !self.active.is_some_and(|ticket| ticket.sentence == sentence) {
            self.urgent = Some(sentence);
        }
    }

    /// Replan from the current selection in either direction. The caller
    /// passes live cache inventory so evicted entries are not mistaken for ready.
    /// An in-flight attempt remains owned and is not scheduled twice.
    pub fn replan_from(&mut self, start: usize, retained: &BTreeSet<usize>) {
        self.replan(start, retained, Some(start));
    }

    /// An explicit retry includes failures before the saved position. The
    /// forward pass still owns priority and protects the selected audio.
    pub fn retry_failures(&mut self, start: usize, retained: &BTreeSet<usize>) {
        self.replan(start, retained, Some(0));
    }

    /// Cache trimming must restore lost audio without treating unrelated
    /// failed sentences as user-requested retries.
    pub fn recover_after_trim(&mut self, retained: &BTreeSet<usize>) {
        self.replan(self.focus, retained, None);
    }

    fn replan(&mut self, start: usize, retained: &BTreeSet<usize>, retry_from: Option<usize>) {
        if self.chapter.is_none() { return; }
        let start = start.min(self.total);
        self.cursor = start;
        self.earlier_cursor = 0;
        self.focus = start;
        self.blocked = None;
        self.waiting_for_alignment = false;
        self.ready = retained.range(..self.total).copied().collect();
        let ready = &self.ready;
        self.unavailable.retain(|sentence| retry_from.is_none_or(|first| *sentence < first) && !ready.contains(sentence));
        self.oversized.retain(|sentence, _| !ready.contains(sentence));
        self.attempted_ahead.clear();
        self.active_before_replan = self.active.is_some();
        if let Some(active) = self.active {
            self.attempted_ahead.insert(active.sentence);
        }
        self.urgent = None;
        if !self.unavailable.contains(&start) { self.prioritize(start); }
    }

    pub fn focus(&self) -> usize { self.focus }

    pub fn waiting_for_alignment(&self) -> bool { self.waiting_for_alignment }

    pub fn preparing(&self) -> Option<usize> { self.active.map(|ticket| ticket.sentence) }

    pub fn alignment_available(&mut self, ticket: Ticket) {
        if self.active == Some(ticket) { self.waiting_for_alignment = false; }
    }

    pub fn next(&mut self) -> Option<Ticket> {
        self.next_ticket(true)
    }

    pub fn next_forward(&mut self) -> Option<Ticket> {
        self.next_ticket(false)
    }

    /// Check after the forward pass had a chance to issue its next ticket.
    /// Earlier failures do not affect continuous playback from the focus.
    pub fn can_prepare_upcoming(&self) -> bool {
        self.chapter.is_some() && self.active.is_none() && self.blocked.is_none()
            && self.cursor == self.total && self.unavailable.range(self.focus..).next().is_none()
    }

    fn next_ticket(&mut self, include_earlier: bool) -> Option<Ticket> {
        let chapter = self.chapter?;
        if self.active.is_some() || self.blocked.is_some() { return None; }
        let sentence = if let Some(urgent) = self.urgent.take() {
            if self.unscheduled_ranges().iter().any(|range| range.contains(&urgent)) {
                self.attempted_ahead.insert(urgent);
            }
            urgent
        } else {
            // Fill the forward window first. Earlier sentences can use spare
            // cache space after the upcoming audio has had its turn.
            loop {
                let cursor = if self.cursor < self.total { &mut self.cursor }
                    else if include_earlier && self.earlier_cursor < self.focus { &mut self.earlier_cursor }
                    else { return None; };
                let sentence = *cursor;
                *cursor += 1;
                let already_attempted = self.attempted_ahead.remove(&sentence);
                if !self.ready.contains(&sentence) && !self.unavailable.contains(&sentence)
                    && !self.oversized.contains_key(&sentence) && !already_attempted {
                    break sentence;
                }
            }
        };
        self.unavailable.remove(&sentence);
        self.attempt = self.attempt.wrapping_add(1);
        let ticket = Ticket { epoch: self.epoch, attempt: self.attempt, chapter, sentence };
        self.active = Some(ticket);
        Some(ticket)
    }

    /// Failed items remain visible and eligible for explicit reprioritization.
    /// Skipped entries are non-speakable cursor items, such as duplicate titles.
    pub fn finish(&mut self, ticket: Ticket, outcome: Outcome) -> bool {
        if self.active != Some(ticket) || self.chapter != Some(ticket.chapter)
            || ticket.epoch != self.epoch { return false; }
        self.active = None;
        let earlier = ticket.sentence < self.focus;
        // An older attempt can provide useful audio. Its backpressure must
        // never stop a new forward plan before that plan gets to run.
        if std::mem::take(&mut self.active_before_replan) && earlier && outcome == Outcome::CacheFull {
            self.attempted_ahead.remove(&ticket.sentence);
            return true;
        }
        self.waiting_for_alignment = outcome == Outcome::RetryAlignment;
        match outcome {
            Outcome::Retained => { self.ready.insert(ticket.sentence); self.unavailable.remove(&ticket.sentence); }
            Outcome::Saved => {
                self.ready.remove(&ticket.sentence);
                self.unavailable.remove(&ticket.sentence);
            }
            Outcome::Skipped => { self.unavailable.remove(&ticket.sentence); }
            Outcome::Unavailable => { self.ready.remove(&ticket.sentence); self.unavailable.insert(ticket.sentence); }
            Outcome::Oversized { frames, rate } => {
                self.ready.remove(&ticket.sentence);
                self.oversized.insert(ticket.sentence, (frames, rate));
            }
            Outcome::CacheFull => { self.ready.remove(&ticket.sentence); self.blocked = Some(ticket.sentence); }
            Outcome::Retry | Outcome::RetryAlignment => {
                // A memory trim invalidated the insertion, not the sentence.
                // Revisit it without discarding a newer urgent selection.
                self.ready.remove(&ticket.sentence);
                self.unavailable.remove(&ticket.sentence);
                self.attempted_ahead.remove(&ticket.sentence);
                let cursor = if earlier { &mut self.earlier_cursor } else { &mut self.cursor };
                *cursor = (*cursor).min(ticket.sentence);
            }
        }
        true
    }

    /// Cache eviction or trimming must immediately revoke the visible ready
    /// state; the scheduler does not automatically thrash by retrying it.
    pub fn evicted(&mut self, sentence: usize) { self.ready.remove(&sentence); }
    /// Requeue lost entries in the protected window. Farther entries may
    /// rotate out while the scan advances, so do not rewind to them.
    pub fn reconcile_retained(&mut self, retained: &BTreeSet<usize>, protected_end: usize) {
        let lost: Vec<_> = self.ready.difference(retained).copied().collect();
        for sentence in lost {
            self.ready.remove(&sentence);
            if sentence >= self.focus && sentence < protected_end
                && !self.active.is_some_and(|active| active.sentence == sentence) {
                self.attempted_ahead.remove(&sentence);
                self.cursor = self.cursor.min(sentence);
            }
        }
    }
    pub fn ready(&self) -> &BTreeSet<usize> { &self.ready }
    /// Failed preparation attempts, distinct from skipped cursor entries.
    pub fn unavailable(&self) -> &BTreeSet<usize> { &self.unavailable }
    pub fn oversized(&self) -> &BTreeMap<usize, (u64, u32)> { &self.oversized }

    fn unscheduled_ranges(&self) -> [std::ops::Range<usize>; 2] {
        [self.earlier_cursor..self.focus, self.cursor..self.total]
    }

    /// Compact, sorted ranges of the same scheduled work counted by status().
    /// Keep retained, failed and already-attempted positions out of the
    /// ordinary pass; an urgent retry or capacity-blocked sentence is waiting.
    pub fn waiting_ranges(&self) -> Vec<std::ops::Range<usize>> {
        if self.chapter.is_none() { return Vec::new(); }
        // The collections are already sorted. Merge them directly instead of
        // allocating and filling another tree every time the UI polls a long
        // chapter, especially after an inventory trim rewinds failed items.
        let mut ranges = Vec::new();
        let unscheduled = self.unscheduled_ranges();
        for range in &unscheduled {
            if range.is_empty() { continue; }
            let mut ready = self.ready.range(range.clone()).copied().peekable();
            let mut attempted = self.attempted_ahead.range(range.clone()).copied().peekable();
            let mut unavailable = self.unavailable.range(range.clone()).copied().peekable();
            let mut oversized = self.oversized.range(range.clone()).map(|(&sentence, _)| sentence).peekable();
            let mut start = range.start;
            while let Some(sentence) = [ready.peek(), attempted.peek(), unavailable.peek(), oversized.peek()]
                .into_iter().flatten().copied().min() {
                if ready.peek() == Some(&sentence) { ready.next(); }
                if attempted.peek() == Some(&sentence) { attempted.next(); }
                if unavailable.peek() == Some(&sentence) { unavailable.next(); }
                if oversized.peek() == Some(&sentence) { oversized.next(); }
                if start < sentence { ranges.push(start..sentence); }
                start = sentence + 1;
            }
            if start < range.end { ranges.push(start..range.end); }
        }
        if let Some(urgent) = self.urgent.filter(|sentence| !unscheduled.iter().any(|range| range.contains(sentence))
            || self.attempted_ahead.contains(sentence) || self.ready.contains(sentence) || self.unavailable.contains(sentence)) {
            ranges.push(urgent..urgent + 1);
        }
        if let Some(blocked) = self.blocked { ranges.push(blocked..blocked + 1); }
        ranges.sort_unstable_by_key(|range| range.start);
        let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
        for range in ranges {
            if let Some(last) = merged.last_mut().filter(|last| range.start <= last.end) {
                last.end = last.end.max(range.end);
            } else { merged.push(range); }
        }
        merged
    }

    /// Sample visible work and its count from the same compact ranges.
    pub fn snapshot(&self) -> (Status, Vec<std::ops::Range<usize>>) {
        let ranges = self.waiting_ranges();
        let status = Status { waiting: ranges.iter().map(|range| range.len()).sum(),
            preparing: self.preparing(), unavailable: self.unavailable.len(), cache_full: self.blocked.is_some() };
        (status, ranges)
    }

    #[cfg(test)]
    pub fn status(&self) -> Status { self.snapshot().0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upcoming_work_can_run_after_the_forward_pass_and_before_backfill() {
        let mut state = ChapterPreload::default();
        state.replace(0, 6, 4);
        assert!(!state.can_prepare_upcoming());
        for sentence in [4, 5] {
            let ticket = state.next_forward().unwrap();
            assert_eq!(ticket.sentence, sentence);
            assert!(!state.can_prepare_upcoming());
            assert!(state.finish(ticket, Outcome::Retained));
        }
        assert_eq!(state.next_forward(), None);
        assert!(state.can_prepare_upcoming());
        assert_waiting(&state, &[0..4]);
        assert_eq!(state.next().unwrap().sentence, 0);
    }

    #[test]
    fn only_a_failure_in_the_forward_range_blocks_upcoming_preparation() {
        let mut state = ChapterPreload::default();
        state.replace(0, 3, 1);
        let ticket = state.next().unwrap();
        assert!(state.finish(ticket, Outcome::Unavailable));
        let ticket = state.next().unwrap();
        assert!(state.finish(ticket, Outcome::Retained));
        assert!(!state.can_prepare_upcoming());

        state.replan_from(2, &BTreeSet::from([2]));
        assert_eq!(state.next_forward(), None);
        assert!(state.can_prepare_upcoming());
        assert_waiting(&state, &[0..1]);
    }

    #[test]
    fn explicit_retry_includes_earlier_failures_and_preserves_ready_audio() {
        let mut state = ChapterPreload::default();
        state.replace(0, 4, 2);
        let retained = BTreeSet::from([0, 2, 3]);
        state.replan_from(2, &retained);
        let failed = state.next().unwrap();
        assert_eq!(failed.sentence, 1);
        assert!(state.finish(failed, Outcome::Unavailable));
        state.replan_from(2, &retained);
        assert!(state.next().is_none(), "restoring the selected sentence does not implicitly retry earlier failures");
        state.retry_failures(2, &retained);
        assert_waiting(&state, &[1..2]);
        let retry = state.next().unwrap();
        assert_eq!(retry.sentence, 1);
        assert_eq!(state.focus(), 2);
        assert!(state.finish(retry, Outcome::Retained));
        assert!(state.next().is_none());
        assert_eq!(state.ready(), &BTreeSet::from([0, 1, 2, 3]));
    }

    fn assert_waiting(state: &ChapterPreload, expected: &[std::ops::Range<usize>]) {
        let ranges = state.waiting_ranges();
        assert_eq!(ranges, expected);
        assert_eq!(ranges.iter().map(|range| range.end - range.start).sum::<usize>(), state.status().waiting);
    }

    #[test]
    fn saving_under_pressure_advances_without_claiming_live_readiness() {
        let mut state = ChapterPreload::default();
        state.replace(2, 3, 0);
        let first = state.next().unwrap();
        assert!(state.finish(first, Outcome::Retained));
        let saved = state.next().unwrap();
        assert_eq!(saved.sentence, 1);
        assert!(state.finish(saved, Outcome::Saved));
        assert_eq!(state.ready(), &BTreeSet::from([0]));
        assert!(!state.status().cache_full);
        assert_waiting(&state, &[2..3]);
        let last = state.next().unwrap();
        assert!(state.finish(last, Outcome::Saved));
        assert!(state.next().is_none());
        state.replan_from(1, &BTreeSet::from([0]));
        assert_eq!(state.next().unwrap().sentence, 1);
    }
    #[test]
    fn waiting_ranges_track_urgent_retries_eviction_and_capacity() {
        let mut state = ChapterPreload::default();
        state.replace(2, 8, 0);
        assert_waiting(&state, &[0..8]);
        let first = state.next().unwrap();
        state.prioritize(5);
        assert_waiting(&state, &[1..8]);
        assert!(state.finish(first, Outcome::Retained));
        let urgent = state.next().unwrap();
        assert_waiting(&state, &[1..5, 6..8]);
        assert!(state.finish(urgent, Outcome::Unavailable));
        assert_waiting(&state, &[1..5, 6..8]);
        state.prioritize(5);
        assert_waiting(&state, &[1..8]);
        let retry = state.next().unwrap();
        assert!(state.finish(retry, Outcome::CacheFull));
        assert_waiting(&state, &[1..8]);
        state.replan_from(3, &BTreeSet::from([3, 6]));
        assert_waiting(&state, &[0..3, 4..6, 7..8]);
        state.cancel();
        assert_waiting(&state, &[]);
    }
    #[test]
    fn admission_eviction_is_requeued_without_retrying_unavailable_items() {
        let mut state = ChapterPreload::default();
        state.replace(0, 5, 0);
        state.replan_from(0, &BTreeSet::from([1, 3, 4]));
        let first = state.next().unwrap();
        assert_eq!(first.sentence, 0);
        assert!(state.finish(first, Outcome::Retained));
        let missing = state.next().unwrap();
        assert_eq!(missing.sentence, 2);
        assert!(state.finish(missing, Outcome::Unavailable));
        assert_eq!(state.next(), None);
        state.reconcile_retained(&BTreeSet::from([0, 1, 3]), 10);
        assert_waiting(&state, &[4..5]);
        let retry = state.next().unwrap();
        assert_eq!(retry.sentence, 4);
        assert!(state.finish(retry, Outcome::Retained));
        assert_eq!(state.next(), None);
        assert_eq!(state.unavailable(), &BTreeSet::from([2]));
    }
    #[test]
    fn rewinding_for_eviction_skips_failed_sentences_until_explicit_retry() {
        let mut state = ChapterPreload::default();
        state.replace(0, 5, 0);
        for (index, outcome) in [(0, Outcome::Retained), (1, Outcome::Retained),
            (2, Outcome::Retained), (3, Outcome::Unavailable), (4, Outcome::Retained)] {
            let ticket = state.next().unwrap();
            assert_eq!(ticket.sentence, index);
            assert!(state.finish(ticket, outcome));
        }
        assert_eq!(state.next(), None);
        state.reconcile_retained(&BTreeSet::from([0, 1, 4]), 10);
        assert_waiting(&state, &[2..3]);
        let retry = state.next().unwrap();
        assert_eq!(retry.sentence, 2);
        assert!(state.finish(retry, Outcome::Retained));
        assert_eq!(state.next(), None);
        assert_eq!(state.unavailable(), &BTreeSet::from([3]));
        state.prioritize(3);
        assert_waiting(&state, &[3..4]);
        let explicit = state.next().unwrap();
        assert_eq!(explicit.sentence, 3);
        assert!(state.finish(explicit, Outcome::Retained));
        assert!(state.unavailable().is_empty());
    }
    #[test]
    fn explicit_replan_allows_failed_sentence_to_be_retried() {
        let mut state = ChapterPreload::default();
        state.replace(0, 2, 0);
        let failed = state.next().unwrap();
        assert!(state.finish(failed, Outcome::Unavailable));
        state.replan_from(0, &BTreeSet::new());
        assert!(state.unavailable().is_empty());
        assert_waiting(&state, &[0..2]);
        assert_eq!(state.next().unwrap().sentence, 0);
    }
    #[test]
    fn trim_rebuilds_lost_audio_without_retrying_failed_focus_or_later_failures() {
        let mut state = ChapterPreload::default();
        state.replace(0, 4, 0);
        for (index, outcome) in [(0, Outcome::Unavailable), (1, Outcome::Retained),
            (2, Outcome::Unavailable), (3, Outcome::Retained)] {
            let ticket = state.next().unwrap();
            assert_eq!(ticket.sentence, index);
            assert!(state.finish(ticket, outcome));
        }
        state.recover_after_trim(&BTreeSet::new());
        assert_eq!(state.unavailable(), &BTreeSet::from([0, 2]));
        assert_waiting(&state, &[1..2, 3..4]);
        for index in [1, 3] {
            let ticket = state.next().unwrap();
            assert_eq!(ticket.sentence, index);
            assert!(state.finish(ticket, Outcome::Retained));
        }
        assert_eq!(state.next(), None);
        state.replan_from(0, &BTreeSet::from([1, 3]));
        assert_eq!(state.next().unwrap().sentence, 0);
    }
    #[test]
    fn urgent_retry_of_a_capacity_blocked_sentence_is_counted_once() {
        let mut state = ChapterPreload::default();
        state.replace(0, 4, 0);
        let blocked = state.next().unwrap();
        state.finish(blocked, Outcome::CacheFull);
        state.prioritize(0);
        assert_waiting(&state, &[0..4]);
        assert!(state.status().cache_full);
    }
    #[test]
    fn busy_alignment_remains_queued_and_status_clears_on_reacquisition() {
        let mut state = ChapterPreload::default();
        state.replace(0, 3, 0);
        let first = state.next().unwrap();
        assert!(state.finish(first, Outcome::RetryAlignment));
        assert!(state.waiting_for_alignment());
        assert_eq!(state.status().waiting, 3);
        assert_eq!(state.status().unavailable, 0);
        let retry = state.next().unwrap();
        state.alignment_available(first);
        assert!(state.waiting_for_alignment());
        state.alignment_available(retry);
        assert!(!state.waiting_for_alignment());
        assert!(state.finish(retry, Outcome::Retained));
        let next = state.next().unwrap();
        assert!(state.finish(next, Outcome::RetryAlignment));
        state.replan_from(2, &BTreeSet::new());
        assert!(!state.waiting_for_alignment());
    }
    #[test]
    fn waiting_ranges_match_count_through_replanning_and_outcomes() {
        let mut state = ChapterPreload::default();
        state.replace(0, 17, 0);
        let mut seed = 0x5eed_u64;
        for _ in 0..20_000 {
            seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
            let index = (seed as usize >> 8) % 17;
            match seed % 9 {
                0 => state.prioritize(index),
                // Actual cache inventory may change independently of the
                // scheduler's previous ready set after eviction or trimming.
                1 => { let ready = (0..17).filter(|i| (seed >> (i % 32)) & 1 == 1).collect(); state.replan_from(index, &ready); },
                2 => { let ready = (0..17).filter(|i| (seed >> (i % 32)) & 1 == 1).collect(); state.recover_after_trim(&ready); },
                3 => state.evicted(index),
                4 => { state.next(); },
                5..=8 => if let Some(ticket) = state.active {
                    let outcome = match (seed >> 5) % 5 {
                        0 => Outcome::Retained, 1 => Outcome::Unavailable,
                        2 => Outcome::CacheFull, 3 => Outcome::Retry, _ => Outcome::Skipped,
                    };
                    state.finish(ticket, outcome);
                },
                _ => unreachable!(),
            }
            let ranges = state.waiting_ranges();
            assert!(ranges.iter().all(|range| range.start < range.end && range.end <= 17));
            assert!(ranges.windows(2).all(|pair| pair[0].end < pair[1].start));
            // Compare exact membership, not only total length: equal counts
            // can still paint the wrong sentence as waiting on the track.
            let actual: BTreeSet<_> = ranges.iter().flat_map(|range| range.clone()).collect();
            let expected: BTreeSet<_> = (0..state.total).filter(|sentence| {
                (((state.earlier_cursor..state.focus).contains(sentence) || *sentence >= state.cursor)
                    && !state.ready.contains(sentence)
                    && !state.attempted_ahead.contains(sentence) && !state.unavailable.contains(sentence))
                    || state.urgent == Some(*sentence) || state.blocked == Some(*sentence)
            }).collect();
            assert_eq!(actual, expected, "state={state:?}");
            assert_eq!(ranges.iter().map(|range| range.end - range.start).sum::<usize>(),
                state.status().waiting, "state={state:?}, ranges={ranges:?}");
        }
    }
    #[test]
    fn million_sentence_waiting_queue_is_one_compact_range() {
        let mut state = ChapterPreload::default();
        state.replace(0, 1_000_000, 20);
        assert_waiting(&state, &[0..1_000_000]);
        let first = state.next().unwrap();
        assert_eq!(first.sentence, 20);
        assert_waiting(&state, &[0..20, 21..1_000_000]);
    }
    #[test]
    fn sequential_work_accepts_only_one_inflight_and_counts_retained_audio() {
        let mut state = ChapterPreload::default();
        state.replace(2, 4, 1);
        let one = state.next().unwrap();
        assert_eq!((one.chapter, one.sentence), (2, 1));
        assert!(state.next().is_none());
        assert!(state.finish(one, Outcome::Retained));
        let two = state.next().unwrap();
        assert!(state.finish(two, Outcome::Unavailable));
        assert_eq!(state.ready().iter().copied().collect::<Vec<_>>(), [1]);
        let three = state.next().unwrap();
        assert_eq!(three.sentence, 3);
        assert!(state.finish(three, Outcome::Retained));
        let earlier = state.next().unwrap();
        assert_eq!(earlier.sentence, 0);
        assert!(state.finish(earlier, Outcome::Retained));
        assert!(state.next().is_none());
    }

    #[test]
    fn seek_priority_runs_next_and_does_not_duplicate_the_sequential_pass() {
        let mut state = ChapterPreload::default();
        state.replace(0, 4, 0);
        let first = state.next().unwrap();
        state.prioritize(3);
        assert_eq!(state.status(), Status { waiting: 3, preparing: Some(0), unavailable: 0, cache_full: false });
        assert!(state.finish(first, Outcome::Retained));
        let urgent = state.next().unwrap();
        assert_eq!(urgent.sentence, 3);
        assert_eq!(state.status(), Status { waiting: 2, preparing: Some(3), unavailable: 0, cache_full: false });
        assert!(state.finish(urgent, Outcome::Retained));
        for sentence in [1, 2] {
            let ticket = state.next().unwrap();
            assert_eq!(ticket.sentence, sentence);
            assert!(state.finish(ticket, Outcome::Retained));
        }
        assert!(state.next().is_none());
        state.evicted(3);
        assert!(!state.ready().contains(&3));
        state.prioritize(3);
        assert_eq!(state.status(), Status { waiting: 1, preparing: None, unavailable: 0, cache_full: false });
        assert_eq!(state.next().unwrap().sentence, 3);
    }

    #[test]
    fn replacement_and_cancel_fence_late_results_even_for_same_chapter() {
        let mut state = ChapterPreload::default();
        state.replace(1, 5, 0);
        let old = state.next().unwrap();
        state.replace(1, 5, 0);
        let current = state.next().unwrap();
        assert!(!state.finish(old, Outcome::Retained));
        assert!(state.ready().is_empty());
        state.cancel();
        assert!(!state.finish(current, Outcome::Retained));
        assert!(state.next().is_none());
    }

    #[test]
    fn failed_or_evicted_items_retry_only_on_request() {
        let mut state = ChapterPreload::default();
        state.replace(0, 1, 0);
        let ticket = state.next().unwrap();
        assert!(state.finish(ticket, Outcome::Unavailable));
        assert!(state.next().is_none());
        state.prioritize(0);
        let retry = state.next().unwrap();
        assert!(!state.finish(ticket, Outcome::Retained));
        assert!(state.finish(retry, Outcome::Retained));
        state.evicted(0);
        assert!(state.next().is_none());
        state.prioritize(0);
        assert_eq!(state.next().unwrap().sentence, 0);
    }

    #[test]
    fn retry_of_failed_ahead_item_is_counted_once_in_waiting() {
        let mut state = ChapterPreload::default();
        state.replace(0, 5, 0);
        state.prioritize(3);
        assert_eq!(state.status(), Status { waiting: 5, preparing: None, unavailable: 0, cache_full: false });
        let ahead = state.next().unwrap();
        assert_eq!(state.status(), Status { waiting: 4, preparing: Some(3), unavailable: 0, cache_full: false });
        assert!(state.finish(ahead, Outcome::Unavailable));
        assert_eq!(state.status().waiting, 4);
        assert_eq!(state.status().unavailable, 1);
        state.prioritize(3);
        assert_eq!(state.status().waiting, 5);
        let retry = state.next().unwrap();
        assert_eq!(retry.sentence, 3);
        assert_eq!(state.status(), Status { waiting: 4, preparing: Some(3), unavailable: 0, cache_full: false });
    }

    #[test]
    fn backward_selection_replans_evicted_and_never_started_sentences() {
        let mut state = ChapterPreload::default();
        state.replace(0, 4, 3);
        let last = state.next().unwrap();
        assert_eq!(last.sentence, 3);
        assert!(state.finish(last, Outcome::Retained));
        let earlier = state.next().unwrap();
        assert_eq!(earlier.sentence, 0);
        assert!(state.finish(earlier, Outcome::Retained));
        let second = state.next().unwrap();
        assert_eq!(second.sentence, 1);
        assert!(state.finish(second, Outcome::CacheFull));
        assert_waiting(&state, &[1..3]);
        assert!(state.next().is_none());
        state.replan_from(1, &BTreeSet::from([0, 3]));
        assert_waiting(&state, &[1..3]);
        for index in 1..3 {
            let ticket = state.next().unwrap();
            assert_eq!(ticket.sentence, index);
            assert!(state.finish(ticket, Outcome::Retained));
        }
        assert!(state.next().is_none());
    }

    #[test]
    fn trim_retries_without_reporting_a_sentence_failure() {
        let mut state = ChapterPreload::default();
        state.replace(0, 4, 0);
        let first = state.next().unwrap();
        assert!(state.finish(first, Outcome::Retry));
        assert_eq!(state.status().unavailable, 0);
        assert_eq!(state.status().waiting, 4);
        assert_eq!(state.next().unwrap().sentence, 0);
    }

    #[test]
    fn forward_selection_skips_obsolete_inflight_and_resumes_at_focus() {
        let mut state = ChapterPreload::default();
        state.replace(0, 12, 0);
        let old = state.next().unwrap();
        state.replan_from(8, &BTreeSet::from([8, 9]));
        assert_eq!(state.focus(), 8);
        assert!(state.finish(old, Outcome::CacheFull));
        assert!(!state.status().cache_full);
        let next = state.next().unwrap();
        assert_eq!(next.sentence, 10);
    }

    #[test]
    fn full_cache_pauses_in_order_and_replan_retries_from_selection() {
        let mut state = ChapterPreload::default();
        state.replace(0, 4, 0);
        let first = state.next().unwrap();
        assert!(state.finish(first, Outcome::Retained));
        let blocked = state.next().unwrap();
        assert!(state.finish(blocked, Outcome::CacheFull));
        assert_eq!(state.status(), Status { waiting: 3, preparing: None, unavailable: 0, cache_full: true });
        assert!(state.next().is_none());
        state.replan_from(1, &BTreeSet::from([0]));
        assert!(!state.status().cache_full);
        assert_eq!(state.next().unwrap().sentence, 1);
    }

    #[test]
    fn skipped_items_are_not_failures_and_retry_clears_failure_state() {
        let mut state = ChapterPreload::default();
        state.replace(0, 3, 0);
        let heading = state.next().unwrap();
        assert!(state.finish(heading, Outcome::Skipped));
        let unavailable = state.next().unwrap();
        assert!(state.finish(unavailable, Outcome::Unavailable));
        assert_eq!(state.status().unavailable, 1);
        assert_eq!(state.unavailable(), &BTreeSet::from([1]));
        assert_eq!(state.status().waiting, 1);
        state.prioritize(1);
        let retry = state.next().unwrap();
        assert_eq!(state.status().unavailable, 0);
        assert!(state.unavailable().is_empty());
        assert!(state.finish(retry, Outcome::Retained));
        assert_eq!(state.status().unavailable, 0);
        state.cancel();
        assert_eq!(state.status().unavailable, 0);
    }

    #[test]
    fn replan_excludes_inflight_work_and_retries_evicted_entries() {
        let mut state = ChapterPreload::default();
        state.replace(0, 3, 0);
        let zero = state.next().unwrap();
        assert!(state.finish(zero, Outcome::Retained));
        let one = state.next().unwrap();
        state.replan_from(0, &BTreeSet::new());
        assert_eq!(state.status(), Status { waiting: 2, preparing: Some(1), unavailable: 0, cache_full: false });
        assert!(state.finish(one, Outcome::Retained));
        let retry = state.next().unwrap();
        assert_eq!(retry.sentence, 0);
        assert!(state.finish(retry, Outcome::Retained));
        assert_eq!(state.next().unwrap().sentence, 2);
    }
}
