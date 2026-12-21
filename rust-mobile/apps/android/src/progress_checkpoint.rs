//! Select only progress supported by what playback actually presented.
use std::time::{Duration, Instant};

/// Keep pause and periodic saves pending until a write succeeds. Failed disk
/// writes are retried at a bounded rate without losing a pause transition.
pub struct SaveSchedule {
    last_success: Instant,
    next_attempt: Instant,
    was_paused: bool,
    pending: bool,
}

impl SaveSchedule {
    pub fn new(now: Instant) -> Self {
        Self { last_success: now, next_attempt: now, was_paused: false, pending: false }
    }

    pub fn due(&mut self, now: Instant, paused: bool, completion_due: bool) -> bool {
        self.pending |= (paused && !self.was_paused) || completion_due
            || now.saturating_duration_since(self.last_success) >= Duration::from_secs(15);
        self.was_paused = paused;
        self.pending && now >= self.next_attempt
    }

    pub fn attempted(&mut self, now: Instant, saved: bool) {
        if saved {
            self.last_success = now;
            self.pending = false;
            self.next_attempt = now;
        } else {
            self.next_attempt = now + Duration::from_secs(2);
        }
    }
}

#[cfg(test)]
#[path = "drain_result.rs"]
mod drain_result_for_test;
#[cfg(test)]
#[path = "sentence_completion.rs"]
mod sentence_completion_for_test;

/// A successful drain of every declared frame confirms the final queued
/// segment, even if synthesis of a later sentence failed. If draining fails,
/// only a segment sampled by the tracker is known to have begun presenting.
/// Cancellation must not overwrite progress selected by a replacement job.
pub fn select<'a, T>(
    alive: bool,
    fully_drained: bool,
    failed: bool,
    queued_last: Option<&'a T>,
    observed_last: Option<&'a T>,
) -> Option<&'a T> {
    if !alive {
        None
    } else if fully_drained {
        queued_last
    } else if failed {
        observed_last
    } else {
        None
    }
}

/// Do not infer completion from an overall job result: an earlier synthesis
/// error can coexist with a successful output drain. Conversely, a drain of
/// only part of a declared sentence must not checkpoint the whole sentence.
pub fn fully_drained(started: bool, requested: bool, stop_succeeded: bool,
    submitted_frames: u64, declared_frames: u64) -> bool {
    started && requested && stop_succeeded && submitted_frames == declared_frames
}

/// A completion can be confirmed one tracker poll after the pause itself.
/// Save that newly confirmed paused sentence once without repeatedly writing it.
#[cfg(feature = "experimental-chapter-sleep-gate")]
pub fn paused_completion_needs_save(paused: bool, key: Option<(usize, usize)>,
    confirmed: bool, last_saved: Option<(usize, usize)>) -> bool {
    paused && confirmed && key.is_some() && key != last_saved
}

/// Frame zero does not establish that the first frame reached the output.
/// Preserve the previous observation when the track has stopped and reports
/// zero; reject a nonzero regression before that observation's start. A poll
/// can skip a short segment entirely, so also retain the latest segment whose
/// start is strictly before the observed position, even if its end has passed.
/// At an exact boundary the next segment has not yet been established.
pub fn observe<T: Clone>(
    segments: &[T], frame: u64, current: &mut Option<T>,
    start: impl Fn(&T) -> u64,
) {
    if frame == 0 { return; }
    let i = segments.partition_point(|segment| start(segment) < frame);
    if let Some(segment) = i.checked_sub(1).and_then(|i| segments.get(i)) {
        *current = Some(segment.clone());
    } else if current.as_ref().is_some_and(|segment| frame <= start(segment)) {
        *current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{drain_result_for_test, select};

    #[test]
    fn failed_pause_checkpoint_retries_with_backoff_and_clears_after_success() {
        use std::time::{Duration, Instant};
        let now = Instant::now();
        let mut schedule = super::SaveSchedule::new(now);
        assert!(schedule.due(now, true, false));
        schedule.attempted(now, false);
        assert!(!schedule.due(now + Duration::from_secs(1), true, false));
        assert!(schedule.due(now + Duration::from_secs(2), true, false));
        schedule.attempted(now + Duration::from_secs(2), true);
        assert!(!schedule.due(now + Duration::from_secs(3), true, false));
        assert!(schedule.due(now + Duration::from_secs(17), true, false));
    }

    #[test]
    fn pause_is_remembered_without_a_frame_and_retry_survives_resume() {
        use std::time::{Duration, Instant};
        let now = Instant::now();
        let mut schedule = super::SaveSchedule::new(now);
        // The caller does not attempt a write until a frame is observed.
        assert!(schedule.due(now, true, false));
        assert!(schedule.due(now + Duration::from_millis(100), true, false));
        schedule.attempted(now + Duration::from_millis(100), false);
        assert!(!schedule.due(now + Duration::from_secs(1), false, false));
        assert!(schedule.due(now + Duration::from_millis(2100), false, false));
    }

    #[cfg(feature = "experimental-chapter-sleep-gate")]
    #[test]
    fn late_confirmation_saves_only_the_new_paused_completion() {
        use super::paused_completion_needs_save as due;
        assert!(due(true, Some((0, 2)), true, None));
        assert!(!due(true, Some((0, 2)), true, Some((0, 2))));
        assert!(due(true, Some((1, 2)), true, Some((0, 2))));
        assert!(!due(true, Some((0, 2)), false, None));
        assert!(!due(false, Some((0, 2)), true, None));
        assert!(!due(true, None, true, None));
    }

    #[test]
    fn failed_playback_saves_the_last_observed_sentence_not_ahead_of_audio() {
        let observed = 12;
        let queued = 15;
        assert_eq!(select(true, false, true, Some(&queued), Some(&observed)), Some(&12));
        assert_eq!(select(true, false, true, Some(&queued), None), None);
    }

    #[test]
    fn drained_playback_saves_last_queued_sentence_even_if_tracker_lagged() {
        assert_eq!(select(true, true, false, Some(&15), Some(&12)), Some(&15));
    }

    #[test]
    fn synthesis_error_after_complete_drain_saves_last_submitted_sentence() {
        let drained = super::fully_drained(true, true, true, 120, 120);
        assert_eq!(select(true, drained, true, Some(&15), Some(&12)), Some(&15));
        let (finished, error) = drain_result_for_test::combine(true, false, Some("next sentence failed".into()), None);
        assert!(!finished);
        assert_eq!(error.as_deref(), Some("next sentence failed"));
    }

    #[test]
    fn no_audio_partial_submission_and_failed_drain_do_not_claim_queued_progress() {
        for drained in [
            super::fully_drained(false, false, true, 0, 0),
            super::fully_drained(true, false, true, 120, 120),
            super::fully_drained(true, true, false, 120, 120),
            super::fully_drained(true, true, true, 119, 120),
        ] {
            assert_eq!(select(true, drained, true, Some(&15), Some(&12)), Some(&12));
        }
        assert_eq!(select(false, true, true, Some(&15), Some(&12)), None);
    }

    #[test]
    fn cancellation_never_saves_an_old_session_checkpoint() {
        assert_eq!(select(false, false, true, Some(&15), Some(&12)), None);
        assert_eq!(select(false, true, false, Some(&15), Some(&12)), None);
    }

    #[test]
    fn startup_failure_does_not_save_a_queued_first_sentence() {
        let segments = [(0, 100), (100, 200)];
        let mut observed = None;
        super::observe(&segments, 0, &mut observed, |s| s.0);
        assert_eq!(select(true, false, true, segments.last(), observed.as_ref()), None);
        super::observe(&segments, 1, &mut observed, |s| s.0);
        assert_eq!(select(true, false, true, segments.last(), observed.as_ref()), Some(&(0, 100)));
        // AudioTrack may report zero after cleanup. Keep the real observation.
        super::observe(&segments, 0, &mut observed, |s| s.0);
        assert_eq!(observed, Some((0, 100)));
    }

    #[test]
    fn regression_before_retained_history_clears_current() {
        let segments = [(100, 200)];
        let mut observed = Some((100, 200));
        super::observe(&segments, 20, &mut observed, |s| s.0);
        assert_eq!(observed, None);
        observed = Some((100, 200));
        super::observe(&segments, 100, &mut observed, |s| s.0);
        assert_eq!(observed, None);
    }

    #[test]
    fn poll_past_a_short_segment_preserves_progress_after_failure() {
        let segments = [(0, 100), (100, 120), (120, 200)];
        let mut observed = None;
        super::observe(&segments, 90, &mut observed, |s| s.0);
        assert_eq!(observed, Some((0, 100)));
        // The next sample skipped the whole second segment. At the boundary,
        // no sample from the third segment has necessarily been presented.
        super::observe(&segments, 120, &mut observed, |s| s.0);
        assert_eq!(select(true, false, true, segments.last(), observed.as_ref()), Some(&(100, 120)));
        super::observe(&segments, 121, &mut observed, |s| s.0);
        assert_eq!(observed, Some((120, 200)));
    }

    #[test]
    fn poll_after_timeline_end_records_last_presented_segment() {
        let segments = [(0, 100), (100, 120)];
        let mut observed = None;
        super::observe(&segments, 120, &mut observed, |s| s.0);
        assert_eq!(observed, Some((100, 120)));
        super::observe(&segments, 130, &mut observed, |s| s.0);
        assert_eq!(observed, Some((100, 120)));
    }

    #[test]
    fn saved_completion_requires_a_confirmed_sentence_boundary() {
        use super::sentence_completion_for_test::SentenceCompletion;
        let first = (0, 0);
        let last = (0, 1);
        let mut tracker = SentenceCompletion::default();
        tracker.begin(first, 0);
        tracker.begin(last, 100);
        tracker.drained(150, false); // output drained, but final synthesis failed
        let checkpoint = select(true, true, true, Some(&last), Some(&first)).unwrap();
        assert!(!tracker.snapshot().contains(checkpoint));
        assert!(tracker.snapshot().contains(&first));

        let mut clean = SentenceCompletion::default();
        clean.begin(first, 0);
        clean.begin(last, 100);
        clean.drained(150, true);
        let checkpoint = select(true, true, false, Some(&last), Some(&first)).unwrap();
        assert!(clean.snapshot().contains(checkpoint));
        assert!(select(false, true, false, Some(&last), Some(&first)).is_none());
    }
}
