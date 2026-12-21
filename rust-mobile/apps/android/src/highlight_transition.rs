//! Paint-only transition weights. The current word is always the strongest
//! mark; outgoing decoration is deliberately faint and never semantic state.
use std::{ops::Range, time::{Duration, Instant}};

pub const MAX_FADE: Duration = Duration::from_millis(120);
const BRIEF_DISPLAY: Duration = Duration::from_millis(20);
const BRIEF_RECOVERY: Duration = Duration::from_millis(40);
const MAX_CLOCK_STEP: Duration = Duration::from_millis(70);

#[derive(Default)]
pub struct WordPaintClock<Scope> {
    last: Option<(Scope, (u64, Instant))>,
}

impl<Scope: PartialEq> WordPaintClock<Scope> {
    /// A timestamp fallback can retreat while this output is still playing.
    /// Keep the last paint position until the clock catches up or the scope ends.
    pub fn observe(&mut self, scope: Option<Scope>, frame: u64, now: Instant) -> (u64, Option<(u64, Instant)>) {
        let previous = self.last.take()
            .filter(|(last_scope, _)| scope.as_ref() == Some(last_scope))
            .map(|(_, clock)| clock);
        let frame = previous.map_or(frame, |(last, _)| last.max(frame));
        self.last = scope.map(|scope| (scope, (frame, now)));
        (frame, previous)
    }
}

fn playback_duration(frames: u64, rate: u32, speed: u32) -> Duration {
    let nanoseconds = u128::from(frames) * 100_000_000_000 / (u128::from(rate) * u128::from(speed));
    Duration::from_nanos(nanoseconds.min(u128::from(u64::MAX)) as u64)
}

fn is_brief(word: &SampledWord, rate: u32, speed: u32, max_ms: u128) -> bool {
    let frames = word.end.saturating_sub(word.start);
    let scaled = u128::from(frames) * 100_000;
    let frame_limit = u128::from(rate) * u128::from(speed) * max_ms;
    frames > 0 && speed >= 150 && scaled <= frame_limit
}

/// Give an already sampled short word a render opportunity when the next
/// clock sample lands in a gap. This deadline never changes the audio clock.
pub struct BriefWordDisplay {
    end: u64,
    until: Instant,
}

impl BriefWordDisplay {
    pub fn new(word: &SampledWord, rate: u32, speed: u32, now: Instant) -> Option<Self> {
        if !is_brief(word, rate, speed, 33) { return None; }
        Some(Self { end: word.end, until: now.checked_add(BRIEF_DISPLAY)? })
    }

    pub fn deadline_in_gap(&self, frame: u64, now: Instant) -> Option<Instant> {
        (frame > self.end && now < self.until).then_some(self.until)
    }
}

/// Carry one brief word through a gap in the same sentence. Keep its lifetime
/// anchored to the sampled clock.
pub struct BriefWordSample {
    pub word: SampledWord,
    expires_at: Instant,
}

impl BriefWordSample {
    pub fn new(word: &SampledWord, frame: u64, rate: u32, speed: u32, sampled_at: Instant) -> Option<Self> {
        if !is_brief(word, rate, speed, BRIEF_RECOVERY.as_millis()) || frame <= word.start || frame > word.end {
            return None;
        }
        let expires_at = sampled_at.checked_add(playback_duration(word.end - frame, rate, speed) + BRIEF_RECOVERY)?;
        Some(Self { word: word.clone(), expires_at })
    }

    /// Both clock samples must belong to the same continuous playback scope.
    /// A short advance across the entire interval can leave a gap to paint it.
    pub fn crossed(word: &SampledWord, previous: (u64, Instant), current: (u64, Instant), rate: u32, speed: u32) -> Option<Self> {
        let (before, previous_at) = previous;
        let (after, sampled_at) = current;
        if before > word.start || after <= word.end || !is_brief(word, rate, speed, BRIEF_RECOVERY.as_millis()) {
            return None;
        }
        if sampled_at.checked_duration_since(previous_at)? > MAX_CLOCK_STEP
            || playback_duration(after - before, rate, speed) > MAX_CLOCK_STEP {
            return None;
        }
        let remaining = BRIEF_RECOVERY.checked_sub(playback_duration(after - word.end, rate, speed))?;
        Some(Self { word: word.clone(), expires_at: sampled_at.checked_add(remaining)? })
    }

    pub fn in_gap(&self, frame: u64, gap_end: u64, rate: u32, speed: u32, sampled_at: Instant) -> Option<Self> {
        if rate == 0 || speed == 0 || frame <= self.word.end || frame >= gap_end || sampled_at >= self.expires_at {
            return None;
        }
        let gap_deadline = sampled_at.checked_add(playback_duration(gap_end - frame, rate, speed))?;
        Some(Self { word: self.word.clone(), expires_at: self.expires_at.min(gap_deadline) })
    }

    pub fn recover(&self, last_displayed_end: u64, now: Instant) -> Option<BriefWordDisplay> {
        if self.word.end <= last_displayed_end || now >= self.expires_at { return None; }
        let until = self.expires_at.min(now.checked_add(BRIEF_DISPLAY)?);
        Some(BriefWordDisplay { end: self.word.end, until })
    }
}

/// Reach full opacity no later than halfway through the remaining word.
/// Skip fades shorter than a frame at the animation's 30 fps limit.
pub fn fade_duration(end: u64, presented: u64, rate: u32, speed_percent: u32) -> Option<Duration> {
    if rate == 0 || speed_percent == 0 { return None; }
    let half_remaining_ms = u128::from(end.saturating_sub(presented)) * 50_000
        / (u128::from(rate) * u128::from(speed_percent));
    let ms = half_remaining_ms.min(MAX_FADE.as_millis()) as u64;
    (ms >= 34).then(|| Duration::from_millis(ms))
}

/// Describes how a timestamp was produced, not its measured accuracy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingSource { Model, Alignment }

#[derive(Clone)]
pub struct SampledWord {
    pub chapter: usize,
    pub source: Range<usize>,
    pub start: u64,
    pub end: u64,
    pub timing_source: TimingSource,
}

/// Only retain outgoing paint when the two observed word intervals actually
/// touch. Polling can skip over a gap or several short words entirely.
pub fn intervals_touch(
    previous: Option<&SampledWord>,
    next: Option<&SampledWord>,
    displayed: &Option<Range<usize>>,
) -> bool {
    match (previous, next, displayed) {
        (Some(old), Some(new), Some(active)) => old.chapter == new.chapter
            && &old.source == active && old.end == new.start,
        _ => false,
    }
}

pub fn previous_for_change(
    previous: &Option<Range<usize>>,
    next: &Option<Range<usize>>,
    same_chapter: bool,
    motion: bool,
    contiguous: bool,
) -> Option<Range<usize>> {
    // An uncovered clock interval is not evidence that the previous word is
    // still spoken. The watcher can skip a short gap between samples, so
    // require adjacent audio intervals as well as adjacent visible states.
    if motion && same_chapter && contiguous && next.is_some() && previous != next {
        previous.clone()
    } else {
        None
    }
}

pub fn opacity(progress: f32) -> (f32, f32) {
    let progress = if progress.is_finite() {
        progress.clamp(0., 1.)
    } else {
        1.
    };
    (0.65 + 0.35 * progress, 0.25 * (1. - progress))
}

/// Keep a recycled view from restarting an already-expired outgoing mark.
/// `remaining` is the fraction of the original transition deadline still left.
pub fn opacity_with_remaining(progress: f32, remaining: f32, active_remaining: f32) -> (f32, f32) {
    let (active, previous) = opacity(progress);
    let remaining = if remaining.is_finite() {
        remaining.clamp(0., 1.)
    } else {
        0.
    };
    let active_remaining = if active_remaining.is_finite() {
        active_remaining.clamp(0., 1.)
    } else {
        0.
    };
    (active.max(1. - 0.35 * active_remaining), previous.min(0.25 * remaining))
}

#[cfg(test)]
#[path = "timeline_sample.rs"]
mod timeline_sample;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fades_fit_the_remaining_word_at_the_current_speed() {
        let fade = |end, presented, speed| fade_duration(end, presented, 24_000, speed);
        assert_eq!(fade(24_000, 0, 100), Some(MAX_FADE));
        assert_eq!(fade(4_800, 0, 100), Some(Duration::from_millis(100)));
        assert_eq!(fade(4_800, 0, 200), Some(Duration::from_millis(50)));
        assert_eq!(fade(4_800, 2_400, 200), None);
        assert_eq!(fade(4_800, 4_800, 100), None);
        assert_eq!(fade(0, 1, 100), None);
        assert_eq!(fade(u64::MAX, 0, 100), Some(MAX_FADE));
        assert_eq!(fade(4_800, 0, 0), None);
        assert_eq!(fade_duration(4_800, 0, 0, 100), None);
    }

    #[test]
    fn a_fast_short_word_survives_a_coalesced_gap_update_only_until_its_deadline() {
        let now = Instant::now();
        let word = SampledWord { chapter: 1, source: 62..65, start: 238_642, end: 239_842,
            timing_source: TimingSource::Model };
        let hold = BriefWordDisplay::new(&word, 24_000, 200, now).unwrap();
        let deadline = now + BRIEF_DISPLAY;
        assert_eq!(hold.deadline_in_gap(239_883, now + Duration::from_micros(227)), Some(deadline));
        assert_eq!(hold.deadline_in_gap(238_462, now), None);
        assert_eq!(hold.deadline_in_gap(239_883, deadline), None);
        assert!(BriefWordDisplay::new(&word, 24_000, 100, now).is_none());
        assert!(BriefWordDisplay::new(&word, 0, 200, now).is_none());
        let longer = SampledWord { end: word.start + 1_600, ..word };
        assert!(BriefWordDisplay::new(&longer, 24_000, 200, now).is_none());
    }

    #[test]
    fn a_gap_snapshot_recovers_the_pending_word_from_the_android_trace() {
        let now = Instant::now();
        let word = SampledWord { chapter: 1, source: 85..88, start: 280_112, end: 281_312,
            timing_source: TimingSource::Model };
        let sample = BriefWordSample::new(&word, 280_946, 24_000, 200, now).unwrap();
        let gap = sample.in_gap(281_339, 283_112, 24_000, 200, now + Duration::from_millis(8)).unwrap();
        let foreground = now + Duration::from_millis(32);
        let display = gap.recover(279_512, foreground).unwrap();
        let next_word = now + Duration::from_millis(8) + Duration::from_nanos(36_937_500);
        assert_eq!(display.deadline_in_gap(281_339, foreground), Some(next_word));
        assert!(gap.recover(word.end, foreground).is_none());
        assert!(gap.recover(279_512, next_word).is_none());
        assert!(sample.in_gap(283_112, 283_112, 24_000, 200, foreground).is_none());
    }

    #[test]
    fn a_stalled_clock_does_not_refresh_a_pending_word() {
        let now = Instant::now();
        let word = SampledWord { chapter: 0, source: 0..3, start: 200, end: 1_400,
            timing_source: TimingSource::Model };
        let sample = BriefWordSample::new(&word, word.end, 24_000, 200, now).unwrap();
        let gap = sample.in_gap(1_500, 12_000, 24_000, 200, now + Duration::from_millis(39)).unwrap();
        assert!(gap.recover(0, now + Duration::from_millis(40)).is_none());
        assert!(sample.in_gap(1_500, 12_000, 24_000, 200, now + Duration::from_millis(40)).is_none());
        assert!(BriefWordSample::new(&word, word.start, 24_000, 200, now).is_none());
        assert!(BriefWordSample::new(&word, word.end, 24_000, 100, now).is_none());
    }

    #[test]
    fn recovers_a_brief_word_crossed_between_android_clock_reads() {
        let now = Instant::now();
        let word = SampledWord { chapter: 1, source: 9..12, start: 150_637, end: 152_437,
            timing_source: TimingSource::Model };
        let before = (149_448, now);
        let sampled_at = now + Duration::from_micros(61_837);
        let after = (152_634, sampled_at);
        let sample = BriefWordSample::crossed(&word, before, after, 24_000, 200).unwrap();
        let gap = sample.in_gap(after.0, 154_237, 24_000, 200, sampled_at).unwrap();
        let foreground = sampled_at + Duration::from_millis(2);
        let display = gap.recover(149_437, foreground).unwrap();
        assert_eq!(display.deadline_in_gap(after.0, foreground), Some(foreground + BRIEF_DISPLAY));
        assert!(gap.recover(word.end, foreground).is_none());
        assert!(sample.in_gap(154_237, 154_237, 24_000, 200, foreground).is_none());
        assert!(BriefWordSample::new(&word, 151_000, 24_000, 200, now).is_some());
    }

    #[test]
    fn crossed_word_recovery_requires_a_short_forward_step_and_a_short_word() {
        let now = Instant::now();
        let word = SampledWord { chapter: 1, source: 9..12, start: 150_637, end: 152_437,
            timing_source: TimingSource::Model };
        let before = (149_448, now);
        let after = (152_634, now + Duration::from_millis(62));
        let crossed = BriefWordSample::crossed;
        assert!(crossed(&word, before, (152_437, after.1), 24_000, 200).is_none());
        assert!(crossed(&word, (150_638, now), after, 24_000, 200).is_none());
        assert!(crossed(&word, (100_000, now), after, 24_000, 200).is_none());
        assert!(crossed(&word, before, (after.0, now + Duration::from_millis(71)), 24_000, 200).is_none());
        assert!(crossed(&word, before, after, 0, 200).is_none());
        assert!(crossed(&word, before, after, 24_000, 100).is_none());
        let long = SampledWord { start: 150_400, ..word };
        assert!(crossed(&long, before, after, 24_000, 200).is_none());
    }

    #[test]
    fn a_running_paint_clock_cannot_return_to_the_previous_word() {
        let now = Instant::now();
        let same_playback = Some((1, 1, 200, 1, 0));
        let mut clock = WordPaintClock::default();
        assert_eq!(clock.observe(same_playback, 170_950, now), (170_950, None));
        let next = now + Duration::from_millis(20);
        assert_eq!(clock.observe(same_playback, 169_780, next), (170_950, Some((170_950, now))));
        assert_eq!(clock.observe(same_playback, 172_550, next), (172_550, Some((170_950, next))));
        assert_eq!(clock.observe(None, 171_100, next), (171_100, None));
        assert_eq!(clock.observe(same_playback, 171_100, next), (171_100, None));
        assert_eq!(clock.observe(Some((2, 2, 200, 1, 0)), 200, next), (200, None));
    }
    #[test]
    fn current_is_always_visibly_stronger_and_previous_disappears() {
        for progress in [0., 0.25, 0.5, 0.75, 1.] {
            let (current, previous) = opacity(progress);
            assert!(current >= 0.65 && current <= 1.);
            assert!((0. ..=0.25).contains(&previous));
            assert!(current > previous);
        }
        assert_eq!(opacity(1.), (1., 0.));
        assert_eq!(opacity(f32::NAN), (1., 0.));
    }
    #[test]
    fn previous_is_never_carried_into_a_new_chapter_or_reduced_motion() {
        let old = Some(1..4);
        let new = Some(5..8);
        assert_eq!(previous_for_change(&old, &new, true, true, true), old);
        assert_eq!(previous_for_change(&old, &new, false, true, true), None);
        assert_eq!(previous_for_change(&old, &new, true, false, true), None);
        assert_eq!(previous_for_change(&old, &old, true, true, true), None);
        assert_eq!(previous_for_change(&old, &None, true, true, true), None);
        assert_eq!(previous_for_change(&None, &new, true, true, true), None);
    }
    #[test]
    fn a_remounted_row_cannot_restart_an_expired_outgoing_mark() {
        // A remount restarts GPUI's animation progress at zero. The monotonic
        // deadline, which is owned by the reader instead of the row, wins.
        assert_eq!(opacity_with_remaining(0., 0., 1.).1, 0.);
        assert_eq!(opacity_with_remaining(0., f32::NAN, 1.).1, 0.);
        assert_eq!(opacity_with_remaining(0., 0.2, 1.).1, 0.05);
        assert_eq!(opacity_with_remaining(1., 0.2, 1.).1, 0.);
    }
    #[test]
    fn a_remounted_row_does_not_restart_the_current_word_fade() {
        assert_eq!(opacity_with_remaining(0., 0., 1.).0, 0.65);
        assert_eq!(opacity_with_remaining(0., 0., 0.).0, 1.);
        assert_eq!(opacity_with_remaining(0., 0., f32::NAN).0, 1.);
        assert!(opacity_with_remaining(0., 0., 0.25).0 > 0.9);
    }
    #[test]
    fn a_presented_unmapped_gap_clears_both_highlights() {
        let intervals = [(1, 10, 0..3), (20, 30, 4..7), (30, 40, 8..11)];
        let sample = |frame| timeline_sample::at_presented_frame(
            &intervals, frame, |item| item.0, |item| item.1,
        ).map(|item| item.2.clone());
        let first = sample(5);
        let gap = sample(15);
        assert_eq!(first, Some(0..3));
        assert_eq!(gap, None);
        assert_eq!(previous_for_change(&first, &gap, true, true, false), None);
        let next = sample(21);
        assert_eq!(previous_for_change(&gap, &next, true, true, false), None);
        // Sampling may jump directly across the 10..20 gap.
        assert_eq!(previous_for_change(&first, &next, true, true, false), None);
        // Contiguous known words still retain their outgoing decoration.
        assert_eq!(previous_for_change(&next, &sample(31), true, true, true), next);
    }

    #[test]
    fn polling_cannot_hide_an_unmapped_gap_or_skipped_word() {
        let make = |source, start, end| SampledWord { chapter: 0, source, start, end, timing_source: TimingSource::Model };
        let first = make(0..3, 1, 10);
        let after_gap = make(4..7, 20, 30);
        let adjacent = make(8..11, 10, 20);
        let displayed = Some(0..3);
        let intervals = [first.clone(), after_gap];
        let sample = |frame| timeline_sample::at_presented_frame(
            &intervals, frame, |word| word.start, |word| word.end,
        );
        // Polls at frames 5 and 25 skip the entire uncovered 10..20 gap.
        assert!(!intervals_touch(sample(5), sample(25), &displayed));
        assert!(intervals_touch(Some(&first), Some(&adjacent), &displayed));
        assert!(!intervals_touch(Some(&first), Some(&adjacent), &None));
        assert!(!intervals_touch(Some(&first), Some(&adjacent), &Some(2..4)));
        let other_chapter = SampledWord { chapter: 1, ..adjacent.clone() };
        assert!(!intervals_touch(Some(&first), Some(&other_chapter), &displayed));
    }
}
