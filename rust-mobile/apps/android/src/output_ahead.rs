//! Sentences with at least some submitted audio beyond the sampled playhead.
//! A submitted prefix is not evidence that the whole sentence is buffered.
use std::collections::BTreeSet;

/// A periodically sampled Java submission count belongs to exactly one job.
/// Complete Rust writes remain a conservative fallback if the bridge fails.
#[derive(Default)]
pub struct SubmissionSnapshot { job: u64, sampled: Option<u64> }

impl SubmissionSnapshot {
    pub fn bind(&mut self, job: u64) { self.job = job; self.sampled = None; }
    pub fn job(&self) -> u64 { self.job }
    pub fn observe(&mut self, job: u64, submitted: u64) {
        if job != 0 && self.job == job {
            self.sampled = Some(self.sampled.map_or(submitted, |old| old.max(submitted)));
        }
    }
    pub fn prefix(&self, complete_writes: u64) -> u64 {
        self.sampled.unwrap_or(0).max(complete_writes)
    }
}

pub fn sentences(
    frame: u64,
    submitted: u64,
    current: Option<(usize, usize)>,
    segments: impl IntoIterator<Item = ((usize, usize), u64, u64)>,
) -> BTreeSet<(usize, usize)> {
    // The Java writer publishes its playback clock during a PCM write, while
    // the Rust submitted prefix is updated only after the whole chunk returns.
    // Until that update lands there is no known submitted interval ahead of
    // this sample, even if a registered segment spans both positions.
    if frame >= submitted { return BTreeSet::new(); }
    segments.into_iter().filter_map(|(key, start, end)| {
        (start < end && start < submitted && end > frame && Some(key) != current).then_some(key)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_counts_submitted_unplayed_audio_and_deduplicates_chunks() {
        let segments = [((0, 1), 0, 100), ((0, 2), 100, 150),
            ((0, 2), 150, 200), ((0, 3), 200, 300)];
        assert_eq!(sentences(50, 100, Some((0, 1)), segments), BTreeSet::new());
        assert_eq!(sentences(50, 160, Some((0, 1)), segments), BTreeSet::from([(0, 2)]));
        assert_eq!(sentences(150, 250, Some((0, 2)), segments), BTreeSet::from([(0, 3)]));
        assert!(sentences(300, 300, None, segments).is_empty());
    }

    #[test]
    fn ignores_empty_and_unsubmitted_segments() {
        assert!(sentences(0, 0, None, [((1, 1), 0, 50)]).is_empty());
        assert!(sentences(0, 20, None, [((1, 1), 10, 10)]).is_empty());
        assert!(sentences(20, 30, None, [((1, 1), 0, 20)]).is_empty());
    }

    #[test]
    fn lagging_submission_snapshot_cannot_create_a_false_ahead_sentence() {
        // This segment was registered before the corresponding write finished.
        let segment = [((0, 2), 50, 200)];
        assert!(sentences(150, 100, None, segment).is_empty());
        assert!(sentences(100, 100, None, segment).is_empty());
        assert_eq!(sentences(100, 101, None, segment), BTreeSet::from([(0, 2)]));
    }

    #[test]
    fn sampled_submission_is_job_scoped_monotonic_and_has_a_fallback() {
        let mut snapshot = SubmissionSnapshot::default();
        snapshot.observe(0, 100);
        assert_eq!(snapshot.prefix(20), 20);
        snapshot.bind(5);
        snapshot.observe(4, 1000);
        snapshot.observe(5, 50);
        snapshot.observe(5, 30);
        assert_eq!(snapshot.prefix(40), 50);
        assert_eq!(snapshot.prefix(70), 70);
        snapshot.bind(6);
        snapshot.observe(5, 1000);
        assert_eq!(snapshot.prefix(8), 8);
    }
}
