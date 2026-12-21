//! Compact chapter progress and exact sentence seek mapping.
use crate::reader_theme::TimelineColors;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Passed, Current, Ahead, Aligned, Prepared, PreparedAligned, Saved, PartlySent, Preparing, Unavailable, Unpronounceable, Oversized, Waiting, PreparedEarlier, Pending }
impl State {
    pub fn color(self, colors: TimelineColors) -> u32 {
        match self {
            Self::Passed => colors.played,
            Self::Current => colors.current,
            Self::Ahead => colors.queued,
            Self::Prepared | Self::Saved => colors.retained,
            Self::Aligned | Self::PreparedAligned => colors.timed,
            Self::PartlySent => colors.partly_sent,
            Self::Preparing => colors.preparing,
            Self::Unavailable | Self::Unpronounceable | Self::Oversized => colors.unavailable,
            Self::Waiting => colors.waiting,
            Self::PreparedEarlier => colors.prepared_earlier,
            Self::Pending => colors.pending,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Passed => "Passed", Self::Current => "Current",
            Self::Ahead => "Queued", Self::Aligned => "Queued, ASR Ready",
            Self::Prepared => "TTS Ready", Self::PreparedAligned => "ASR Ready", Self::Saved => "Saved audio",
            Self::PartlySent => "Partly sent",
            Self::Preparing => "Preparing", Self::Unavailable => "Could not prepare", Self::Unpronounceable => "Could not speak",
            Self::Oversized => "Too large to cache", Self::Waiting => "Waiting",
            Self::PreparedEarlier => "Prepared earlier", Self::Pending => "Not prepared",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run { pub start: usize, pub end: usize, pub state: State }

pub struct ChapterTrack {
    pub runs: Vec<Run>,
    pub current_audio: Option<State>,
}

/// Read the same state that is painted, including its precedence rules.
pub fn state_at(runs: &[Run], index: usize) -> Option<State> {
    let position = runs.partition_point(|run| run.end <= index);
    runs.get(position).filter(|run| run.start <= index && index < run.end).map(|run| run.state)
}

/// Queued, prepared and saved are disjoint, sorted sets within the visible tail.
pub fn preparation_backlog(tail: Range<usize>, queued: &[usize], prepared: &[usize], saved: &[usize],
    partial: Option<usize>, preparing: Option<usize>) -> usize {
    let still_pending = |index| tail.contains(&index) &&
        queued.binary_search(&index).is_err() && prepared.binary_search(&index).is_err() && saved.binary_search(&index).is_err();
    let partial_work = partial.is_some_and(still_pending);
    let preparing_work = preparing.is_some_and(|index| Some(index) != partial && still_pending(index));
    tail.len().saturating_sub(queued.len() + prepared.len() + saved.len() + usize::from(partial_work) + usize::from(preparing_work))
}

/// Paint contiguous runs. Keep the selected sentence's readiness available for
/// previews while the track marks the playhead.
pub fn chapter_track(total: usize, passed: usize, ahead: &[usize], prepared: &[usize], aligned: &[usize], preparing: Option<usize>, partial: Option<usize>, waiting: Range<usize>, generated: &[Range<usize>], unavailable: &[usize], oversized: &[usize], saved: &[usize], current_failed: bool) -> ChapterTrack {
    if total == 0 { return ChapterTrack { runs: Vec::new(), current_audio: None }; }
    if passed >= total {
        return ChapterTrack { runs: vec![Run { start: 0, end: total, state: State::Passed }], current_audio: None };
    }
    let current = passed;
    let audio_state_at = |index| {
        if index == current && current_failed { State::Unpronounceable }
        else if ahead.binary_search(&index).is_ok() {
            if aligned.binary_search(&index).is_ok() { State::Aligned } else { State::Ahead }
        } else if partial == Some(index) { State::PartlySent }
        else if prepared.binary_search(&index).is_ok() {
            if aligned.binary_search(&index).is_ok() { State::PreparedAligned } else { State::Prepared }
        } else if saved.binary_search(&index).is_ok() { State::Saved }
        else if preparing == Some(index) { State::Preparing }
        else if unavailable.binary_search(&index).is_ok() { State::Unavailable }
        else if oversized.binary_search(&index).is_ok() { State::Oversized }
        else if waiting.contains(&index) { State::Waiting }
        else if generated.get(generated.partition_point(|range| range.end <= index))
            .is_some_and(|range| range.contains(&index)) { State::PreparedEarlier }
        else { State::Pending }
    };
    let mut points = vec![0, current, current + 1, total];
    for &index in ahead.iter().chain(prepared).chain(unavailable).chain(oversized).chain(saved) {
        if index < total { points.extend([index, index + 1]); }
    }
    for index in preparing.into_iter().chain(partial).filter(|&index| index < total) {
        points.extend([index, index + 1]);
    }
    if !waiting.is_empty() { points.extend([waiting.start.min(total), waiting.end.min(total)]); }
    for range in generated { points.extend([range.start.min(total), range.end.min(total)]); }
    points.sort_unstable(); points.dedup();
    let mut out: Vec<Run> = Vec::new();
    for pair in points.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let state = if start < current { State::Passed }
            else if start == current && !current_failed && unavailable.binary_search(&start).is_err()
                && oversized.binary_search(&start).is_err() { State::Current }
            else { audio_state_at(start) };
        if let Some(last) = out.last_mut().filter(|last| last.state == state && last.end == start) {
            last.end = end;
        } else { out.push(Run { start, end, state }); }
    }
    ChapterTrack { runs: out, current_audio: Some(audio_state_at(current)) }
}

pub fn sentence_at(fraction: f32, total: usize) -> Option<usize> {
    if total == 0 || !fraction.is_finite() { return None; }
    Some(((fraction.clamp(0., 1.) as f64 * total as f64).floor() as usize).min(total - 1))
}

pub fn accessible_sentence(value: f64, total: usize) -> Option<usize> {
    if total == 0 || !value.is_finite() { return None; }
    Some((value.round().clamp(1., total as f64) as usize).saturating_sub(1))
}

pub fn duration_label(estimate: u64, minimum: Option<u64>, compact: bool) -> String {
    match minimum {
        Some(0) => "unknown".into(),
        // Clock formatting preserves the seconds already rounded down.
        Some(seconds) if compact => format!("at least {}", crate::pace_estimate::format_clock(seconds)),
        Some(seconds) => format!("at least {seconds} seconds"),
        None => format!("{}{}", if compact { "~" } else { "approximately " }, crate::pace_estimate::format_duration(estimate)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_and_retained_segments_keep_their_shared_colors_in_every_theme() {
        use crate::reader_theme::Theme;
        for theme in [Theme::Dark, Theme::Sepia, Theme::Light] {
            let colors = theme.timeline_colors();
            assert_ne!(colors.queued, colors.retained);
            assert_eq!(State::Ahead.color(colors), colors.queued);
            assert_eq!(State::Prepared.color(colors), colors.retained);
            assert_eq!(State::PartlySent.color(colors), colors.partly_sent);
            assert_eq!(State::Aligned.color(colors), State::PreparedAligned.color(colors));
        }
    }

    #[test]
    fn playback_backlog_excludes_ready_and_in_flight_audio_without_double_counting() {
        assert_eq!(preparation_backlog(6..16, &[6, 7], &[11], &[], Some(8), Some(9)), 5);
        assert_eq!(preparation_backlog(6..16, &[6, 7], &[11], &[], Some(8), Some(8)), 6);
        assert_eq!(preparation_backlog(6..16, &[6, 7], &[11], &[], Some(11), Some(7)), 7);
        assert_eq!(preparation_backlog(6..16, &[6, 7], &[11], &[8, 9], Some(9), Some(10)), 4);
        assert_eq!(preparation_backlog(6..16, &[], &[], &[], Some(5), Some(16)), 10);
    }
    #[test]
    fn exact_runs_distinguish_current_ahead_and_pending() {
        let track = chapter_track(7, 2, &[2, 3], &[5], &[3, 5], Some(6), None, 0..0, &[], &[], &[], &[], false);
        assert_eq!(track.runs, vec![
            Run { start: 0, end: 2, state: State::Passed },
            Run { start: 2, end: 3, state: State::Current },
            Run { start: 3, end: 4, state: State::Aligned },
            Run { start: 4, end: 5, state: State::Pending },
            Run { start: 5, end: 6, state: State::PreparedAligned },
            Run { start: 6, end: 7, state: State::Preparing },
        ]);
        let empty = chapter_track(0, 0, &[], &[], &[], None, None, 0..0, &[], &[], &[], &[], false);
        assert!(empty.runs.is_empty());
        assert_eq!(empty.current_audio, None);
    }

    #[test]
    fn selected_sentence_keeps_its_marker_while_preparation_advances() {
        for (prepared, preparing, expected) in [
            (&[][..], Some(2), State::Preparing),
            (&[2][..], None, State::Prepared),
        ] {
            let track = chapter_track(4, 2, &[], prepared, &[], preparing, None, 2..4, &[], &[], &[], &[], false);
            assert_eq!(state_at(&track.runs, 2), Some(State::Current));
            assert_eq!(track.current_audio, Some(expected));
        }
    }
    #[test]
    fn seek_clamps_edges_and_handles_long_chapters() {
        assert_eq!(sentence_at(0., 1000), Some(0));
        assert_eq!(sentence_at(0.5, 1000), Some(500));
        assert_eq!(sentence_at(1., 1000), Some(999));
        assert_eq!(sentence_at(f32::NAN, 5), None);
        assert_eq!(sentence_at(0.5, 0), None);
        assert_eq!(accessible_sentence(2.6, 4), Some(2));
        assert_eq!(accessible_sentence(99., 4), Some(3));
        assert_eq!(accessible_sentence(f64::NAN, 4), None);
    }
    #[test]
    fn preview_uses_the_painted_state_and_rejects_outside_indices() {
        let track = chapter_track(6, 1, &[2], &[4], &[4], Some(3), None, 4..9, &[], &[], &[], &[], false).runs;
        assert_eq!((0..6).map(|index| state_at(&track, index)).collect::<Vec<_>>(),
            vec![Some(State::Passed), Some(State::Current), Some(State::Ahead),
                Some(State::Preparing), Some(State::PreparedAligned), Some(State::Waiting)]);
        assert_eq!(state_at(&track, 6), None);
        assert_eq!(state_at(&[], 0), None);
        let prepared = chapter_track(4, 0, &[2], &[1, 2], &[], None, None, 0..0, &[], &[], &[], &[], false).runs;
        assert_eq!(state_at(&prepared, 1), Some(State::Prepared));
        assert_eq!(state_at(&prepared, 2), Some(State::Ahead));
    }

    #[test]
    fn evicted_audio_is_distinct_from_ready_waiting_and_unprepared_audio() {
        let track = chapter_track(12, 1, &[2], &[4, 9], &[9], Some(3), None, 6..8, &[0..7, 9..10], &[], &[], &[0, 2, 6, 8], false).runs;
        use State::*;
        assert_eq!((0..12).map(|index| state_at(&track, index).unwrap()).collect::<Vec<_>>(),
            vec![Passed, Current, Ahead, Preparing, Prepared, PreparedEarlier, Saved,
                Waiting, Saved, PreparedAligned, Pending, Pending]);
        assert_eq!(PreparedEarlier.label(), "Prepared earlier");
    }

    #[test]
    fn failure_state_is_subordinate_to_ready_audio_and_active_preparation() {
        let track = chapter_track(6, 1, &[], &[3], &[], Some(4), None, 0..0, &[], &[0, 2, 3, 4], &[1], &[], false).runs;
        use State::*;
        assert_eq!((0..6).map(|index| state_at(&track, index).unwrap()).collect::<Vec<_>>(),
            vec![Passed, Oversized, Unavailable, Prepared, Preparing, Pending]);
        assert_eq!(Unavailable.label(), "Could not prepare");
    }

    #[test]
    fn partial_submission_remains_visible_until_the_output_is_fully_queued() {
        let track = |ahead: &[usize], prepared: &[usize]| {
            chapter_track(4, 0, ahead, prepared, &[], Some(2), Some(2), 1..4, &[], &[], &[], &[], false).runs
        };
        assert_eq!(state_at(&track(&[], &[]), 2), Some(State::PartlySent));
        assert_eq!(state_at(&track(&[], &[2]), 2), Some(State::PartlySent));
        assert_eq!(state_at(&track(&[2], &[]), 2), Some(State::Ahead));
    }

    #[test]
    fn confirmed_completion_paints_every_sentence_as_passed() {
        let track = chapter_track(5, 5, &[], &[], &[], None, None, 0..0, &[], &[], &[4], &[], false);
        assert_eq!(track.runs, vec![Run { start: 0, end: 5, state: State::Passed }]);
        assert_eq!(track.current_audio, None);
        assert_eq!(state_at(&track.runs, 4), Some(State::Passed));
    }
}
