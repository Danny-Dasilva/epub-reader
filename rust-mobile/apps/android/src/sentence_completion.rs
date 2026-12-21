//! Completion follows confirmed sentence boundaries and the presented frame,
//! never the selected sentence or the amount merely queued to AudioTrack.
use crate::queue_state::PlayedSentences;
use std::{collections::{BTreeMap, BTreeSet, VecDeque}, sync::Arc};

type Key = (usize, usize);
#[derive(Default)]
pub struct SentenceCompletion {
    current: Option<(Key, u64)>,
    pending: VecDeque<(Key, u64)>,
    completed: Arc<BTreeSet<Key>>,
    played: BTreeMap<usize, Arc<PlayedSentences>>,
    high_water: u64,
}
impl SentenceCompletion {
    fn mark(&mut self, key: Key) {
        if self.completed.contains(&key) { return; }
        Arc::make_mut(self.played.entry(key.0).or_default()).mark(key.1);
        let completed = Arc::make_mut(&mut self.completed);
        completed.insert(key);
        // Bound the painting snapshot. The chapter statistic uses the bitmap.
        while completed.len() > 300 { completed.pop_first(); }
    }
    /// Called at a new output segment after the previous segment was submitted.
    /// Consecutive segments with the same key may be streaming chunks.
    pub fn begin(&mut self, key: Key, start: u64) {
        if let Some((previous, first)) = self.current {
            if previous != key {
                if start > first { self.pending.push_back((previous, start)); }
                self.current = Some((key, start));
            }
        } else { self.current = Some((key, start)); }
    }
    /// Zero and regressing samples are not evidence of forward presentation.
    pub fn observe(&mut self, frame: u64) {
        if frame == 0 || frame < self.high_water { return; }
        self.high_water = frame;
        while self.pending.front().is_some_and(|(_, end)| *end <= frame) {
            if let Some((key, _)) = self.pending.pop_front() {
                self.mark(key);
            }
        }
    }
    /// When synthesis is sealed and all handoff chunks reached the output,
    /// a presented final segment can complete without waiting for a new one.
    pub fn observe_submitted(&mut self, frame: u64, key: Key, end: u64, submitted: u64, eligible: bool) {
        if frame == 0 || frame < self.high_water { return; }
        self.observe(frame);
        if eligible && submitted >= end && frame >= end
            && self.current.is_some_and(|(current, start)| current == key && end > start) {
            self.mark(key);
        }
    }
    /// A clean, complete drain establishes the final sentence's end. On an
    /// error only previously established boundaries may be committed.
    pub fn drained(&mut self, end: u64, clean: bool) {
        self.observe(end);
        if clean {
            if let Some((key, start)) = self.current.filter(|(_, start)| end > *start) {
                let _ = start;
                self.mark(key);
            }
        }
    }
    pub fn snapshot(&self) -> Arc<BTreeSet<Key>> { self.completed.clone() }

    pub fn played_in_chapter(&self, chapter: usize) -> Option<Arc<PlayedSentences>> {
        self.played.get(&chapter).cloned()
    }

    pub fn played_chapters(&self) -> BTreeMap<usize, Arc<PlayedSentences>> { self.played.clone() }

    /// Audio still ahead of the playhead, with a known end and every frame
    /// submitted. A streamed prefix is insufficient until synthesis and
    /// handoff seal the sentence.
    pub fn fully_submitted(
        &self, frame: u64, submitted: u64, last: Option<(Key, u64)>,
        mut eligible: impl FnMut(Key) -> bool,
    ) -> BTreeSet<Key> {
        let last = last.filter(|(key, end)| self.current.is_some_and(|(current, start)|
            *key == current && *end > start));
        self.pending.iter().copied().chain(last)
            .filter_map(|(key, end)| (frame < end && end <= submitted && eligible(key)).then_some(key))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streaming_chunks_need_next_sentence_and_presented_boundary() {
        let mut s = SentenceCompletion::default();
        s.begin((0, 0), 0); s.begin((0, 0), 25);
        s.observe(30); assert!(s.snapshot().is_empty());
        s.begin((0, 1), 50); s.observe(49); assert!(s.snapshot().is_empty());
        s.observe(50); assert_eq!(&*s.snapshot(), &BTreeSet::from([(0, 0)]));
    }
    #[test]
    fn cancelled_and_error_final_chunks_do_not_mark_incomplete_sentences() {
        let mut s = SentenceCompletion::default();
        s.begin((0, 2), 0); s.begin((0, 3), 60);
        s.drained(100, false);
        assert_eq!(&*s.snapshot(), &BTreeSet::from([(0, 2)]));
        let mut cancelled = SentenceCompletion::default();
        cancelled.begin((1, 7), 0); cancelled.observe(99);
        assert!(cancelled.snapshot().is_empty());
    }
    #[test]
    fn clean_drain_completes_last_but_not_empty_or_unstarted() {
        let mut s = SentenceCompletion::default();
        s.drained(0, true); assert!(s.snapshot().is_empty());
        s.begin((2, 8), 0); s.drained(0, true); assert!(s.snapshot().is_empty());
        s.drained(50, true); assert_eq!(&*s.snapshot(), &BTreeSet::from([(2, 8)]));
    }
    #[test]
    fn regressing_samples_do_not_complete_new_boundaries() {
        let mut s = SentenceCompletion::default();
        s.begin((0, 0), 0); s.observe(70); s.begin((0, 1), 60);
        s.observe(60); assert!(s.snapshot().is_empty());
        s.observe(70); assert!(s.snapshot().contains(&(0, 0)));
    }
    #[test]
    fn session_history_stays_bounded() {
        use crate::queue_state::{AlignmentHistory, QueueState};
        let mut s = SentenceCompletion::default();
        for sentence in 0..400 { s.begin((0, sentence), sentence as u64 * 10); }
        s.observe(4000);
        let completed = s.snapshot();
        assert_eq!(completed.len(), 300);
        assert!(!completed.contains(&(0, 0)));
        assert!(completed.contains(&(0, 398)));
        let mut history = AlignmentHistory::default();
        history.observe(0, 400, &QueueState::default(), &BTreeSet::new());
        assert!(history.observe_played(0, 400, &s.played_in_chapter(0).unwrap()));
        let empty = BTreeSet::new();
        assert_eq!(history.tts_count(0, 0..400, None, &empty, &empty, None), 399);
        s.drained(4000, true);
        assert!(history.observe_played(0, 400, &s.played_chapters()[&0]));
        assert_eq!(history.tts_count(0, 0..400, None, &empty, &empty, None), 400);
    }
    #[test]
    fn current_sentence_completes_without_a_following_sentence() {
        let mut s = SentenceCompletion::default();
        let key = (0, 1);
        s.begin(key, 0);
        s.observe_submitted(50, key, 100, 100, true); // not yet presented
        s.observe_submitted(100, key, 100, 99, true); // partially submitted
        s.observe_submitted(100, key, 100, 100, false); // handoff still open or failed
        assert!(s.snapshot().is_empty());
        s.observe_submitted(100, key, 100, 100, true);
        assert!(s.snapshot().contains(&key));
        let prior = s.snapshot();
        s.observe_submitted(101, key, 100, 100, true);
        assert!(Arc::ptr_eq(&prior, &s.snapshot())); // no repeated copy-on-write
    }
    #[test]
    fn current_completion_ignores_regressions_and_mismatched_keys() {
        let mut s = SentenceCompletion::default();
        s.begin((0, 1), 0);
        s.observe(100);
        s.observe_submitted(90, (0, 1), 90, 90, true);
        s.observe_submitted(100, (0, 2), 90, 90, true);
        s.observe_submitted(100, (0, 1), 0, 100, true);
        assert!(s.snapshot().is_empty());
    }

    #[test]
    fn ready_output_excludes_partial_unsealed_and_already_presented_audio() {
        let mut s = SentenceCompletion::default();
        s.begin((0, 0), 0);
        s.begin((0, 1), 100);
        s.begin((0, 1), 150);
        let last = Some(((0, 1), 200));
        assert_eq!(s.fully_submitted(0, 175, last, |_| true), BTreeSet::from([(0, 0)]));
        assert_eq!(s.fully_submitted(0, 200, last, |key| key == (0, 1)), BTreeSet::from([(0, 1)]));
        assert_eq!(s.fully_submitted(100, 200, last, |_| true), BTreeSet::from([(0, 1)]));
        assert!(s.fully_submitted(200, 200, last, |_| true).is_empty());
        assert!(s.fully_submitted(100, 200, Some(((0, 2), 200)), |_| true).is_empty());
    }
}
