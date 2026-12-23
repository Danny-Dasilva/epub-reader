//! Coalesced sentence-level track states. Boundaries come from sparse queue
//! locations and ranges, so long uniform chapters do not create one view per
//! sentence and individual state changes remain at their exact positions.
use crate::queue_state::QueueState;
use std::{collections::{BTreeMap, BTreeSet}, ops::Range};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Played, Current, Aligned, Retained, Saved, Queued, PartlySent, Preparing, Waiting, Unavailable, Oversized, Checking, PreparedEarlier, Pending }

impl State {
    /// Compact descriptions for the seek preview; these match the painted state.
    pub fn seek_label(self) -> &'static str {
        match self {
            Self::Played => "Passed", Self::Current => "Current", Self::Aligned => "ASR Ready",
            Self::Retained => "TTS Ready", Self::Saved => "Saved audio", Self::Queued => "Queued", Self::PartlySent => "Partly sent",
            Self::Preparing => "Preparing", Self::Waiting => "Waiting",
            Self::Unavailable => "Could not prepare",
            Self::Oversized => "Too large to cache",
            Self::Checking => "Checking audio", Self::PreparedEarlier => "Prepared earlier",
            Self::Pending => "Not prepared",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run { pub range: Range<usize>, pub state: State }

/// Use the same coalesced runs as the track paint, including state priority.
pub fn state_at(runs: &[Run], index: usize) -> Option<State> {
    let index_in_runs = runs.partition_point(|run| run.range.end <= index);
    runs.get(index_in_runs).filter(|run| run.range.contains(&index)).map(|run| run.state)
}

/// Do not show an empty queue while the saved-audio inventory is unknown.
pub fn summary(current: usize, total: usize, playing: bool, checking: bool,
    preload_active: bool, queued: usize, prepared: usize) -> String {
    if checking {
        format!("Sentence {current}/{total} · checking audio")
    } else if playing {
        format!("Sentence {current}/{total} · {queued} queued")
    } else if preload_active {
        format!("Sentence {current}/{total} · {prepared} prepared")
    } else {
        format!("Sentence {current} of {total}")
    }
}

/// Show complete queued sentences and partly submitted sentences separately.
pub fn queue_summary(waiting: usize, queued: usize, ahead: usize) -> String {
    if waiting > 0 {
        format!("{waiting} to prepare · {queued} queued · {ahead} sent ahead")
    } else {
        format!("{queued} queued · {ahead} sent ahead")
    }
}

/// Keep the ready count next to the queue when there is no additional work to show.
/// The accessible summary describes submitted audio separately.
pub fn queue_visual_lines(waiting: usize, queued: usize, ahead: usize, compact_ready: Option<usize>) -> (String, Option<String>) {
    if waiting > 0 {
        (format!("{waiting} to prepare · {queued} queued"),
            (ahead > 0).then(|| format!("{ahead} sent ahead")))
    } else if let Some(ready) = compact_ready.filter(|_| ahead == 0) {
        (format!("{queued} queued · {ready} ready ahead"), None)
    } else {
        (queue_summary(waiting, queued, ahead), None)
    }
}

/// Use complete wrapping items on compact screens. The slider still describes
/// submitted audio as sent ahead and keeps it separate from playable audio.
pub fn compact_queue_labels(waiting: usize, queued: usize, ahead: usize) -> [String; 3] {
    [format!("{waiting} to prepare"), format!("{queued} queued"), format!("{ahead} sent")]
}

/// Keep outstanding stopped preparation visible even when the detailed
/// status panel is clipped or scrolled at large system font sizes.
pub const CACHE_FULL: &str = "Audio cache full · Play or seek ahead";

pub fn stopped_preload_visual(waiting: usize, cache_full: bool) -> Option<(String, Option<String>)> {
    match (waiting, cache_full) {
        (0, false) => None,
        (0, true) => Some((CACHE_FULL.into(), None)),
        (waiting, false) => Some((format!("{waiting} to prepare"), None)),
        (waiting, true) => Some((format!("{waiting} to prepare"), Some(CACHE_FULL.into()))),
    }
}

/// Keep the inventory check visible where queue counts normally appear.
/// A seek preview takes that space until the gesture finishes.
pub fn pinned_queue_status(playing: bool, checking: bool,
    waiting: usize, queued: usize, ahead: usize) -> Option<String> {
    if !playing { return None; }
    Some(if checking { "Checking saved audio…".into() } else { queue_summary(waiting, queued, ahead) })
}

/// Keep the slider's stable accessible name while exposing the same progress
/// and queue context that sighted readers see beside it.
pub fn slider_description(summary: &str, queue: Option<&str>, prepared: Option<&str>,
    loading: Option<&str>, preparing: Option<&str>) -> String {
    let mut result = summary.to_owned();
    for text in [queue, prepared, loading, preparing].into_iter().flatten().filter(|text| !text.is_empty()) {
        result.push_str(". ");
        result.push_str(text);
    }
    result
}

/// Sentences from `start` whose speech is complete, counted from the painted
/// runs so the number always matches the ready part of the bar.
/// `spoken` counts the sentences of a stored range that are read out.
pub fn ready_from(runs: &[Run], start: usize, spoken: impl Fn(Range<usize>) -> usize) -> usize {
    runs.iter().filter(|run| matches!(run.state, State::Aligned | State::Retained | State::Saved | State::Queued))
        .map(|run| run.range.start.max(start)..run.range.end).filter(|range| !range.is_empty()).map(spoken).sum()
}

/// Show chapter TTS coverage alongside fully playable audio near the position.
pub fn compact_audio_status(covered: usize, total: usize, ready: Option<usize>, playing: bool) -> String {
    match ready {
        Some(ready) => {
            let scope = if playing { "ready ahead" } else { "ready" };
            format!("TTS {covered}/{total} · {ready} {scope}")
        }
        None => format!("TTS {covered}/{total}"),
    }
}

/// Split failures around the current selection so the forward-only retry
/// action does not imply that earlier failures will also be retried.
pub fn failure_counts(unavailable: &BTreeSet<usize>, start: usize, current: usize, end: usize) -> (usize, usize) {
    if start >= end { return (0, 0); }
    let current = current.clamp(start, end);
    (unavailable.range(start..current).count(), unavailable.range(current..end).count())
}

pub fn preload_waiting_status(waiting: usize, preparing: Option<usize>, failed_before: usize, failed_ahead: usize,
    cache_full: bool, alignment_busy: bool) -> Option<String> {
    let mut parts = Vec::new();
    if waiting > 0 { parts.push(format!("To prepare: {waiting}")); }
    if let Some(sentence) = preparing { parts.push(format!("Preparing sentence {}", sentence + 1)); }
    if failed_ahead > 0 { parts.push(format!("{failed_ahead} not prepared from here")); }
    if failed_before > 0 { parts.push(format!("{failed_before} not prepared earlier")); }
    if cache_full { parts.push("temporary audio cache full; play or move forward to prepare more".into()); }
    if alignment_busy { parts.push("waiting for word timing".into()); }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Keep the spoken summary and the visible preparation status in sync.
pub fn preparation_label(display_index: Option<usize>, phase: crate::queue_state::PreparationPhase) -> String {
    let phase = preparation_phase_label(phase);
    display_index.map(|index| format!("Preparing sentence {} · {phase}", index + 1))
        .unwrap_or_else(|| format!("Preparing {phase}"))
}

pub fn chapter_preparation_label(chapter: usize, phase: crate::queue_state::PreparationPhase) -> String {
    format!("Preparing chapter {} · {}", chapter + 1, preparation_phase_label(phase))
}

fn preparation_phase_label(phase: crate::queue_state::PreparationPhase) -> &'static str {
    match phase {
        crate::queue_state::PreparationPhase::Speech => "speech",
        crate::queue_state::PreparationPhase::WordTiming => "word timing",
    }
}

/// Count scheduled sentence indexes inside the speakable portion of a chapter.
/// The scheduler's ranges are sorted and disjoint; clipping them also handles
/// a duplicated chapter heading that the speech cursor intentionally skips.
pub fn count_waiting_in_range(ranges: &[Range<usize>], start: usize, end: usize) -> usize {
    ranges.iter().map(|range| range.end.min(end).saturating_sub(range.start.max(start))).sum()
}

/// Count planned sentences that are not already represented by retained audio,
/// a handoff, or submitted-ahead output. Sources are sampled together by the
/// UI and can overlap; each sentence is excluded at most once.
pub fn count_unprepared_waiting(
    waiting: Option<crate::queue_state::Waiting>, chapter: usize, start: usize, end: usize,
    retained: &BTreeSet<(usize, usize)>, queued: &BTreeMap<(usize, usize), usize>,
    ahead: &BTreeSet<(usize, usize)>,
) -> usize {
    let Some(waiting) = waiting.filter(|waiting| waiting.chapter == chapter) else { return 0; };
    let start = start.max(waiting.start);
    let end = end.min(waiting.end);
    if start >= end { return 0; }
    // These ordered sets are already maintained for the track. Count their
    // union directly to avoid allocating another tree on each reader redraw.
    let represented = retained.range((chapter, start)..(chapter, end)).count()
        + queued.range((chapter, start)..(chapter, end))
            .filter(|(key, _)| !retained.contains(key)).count()
        + ahead.range((chapter, start)..(chapter, end))
            .filter(|key| !retained.contains(key) && !queued.contains_key(key)).count();
    (end - start).saturating_sub(represented)
}

/// An independently finishing preload must not also be counted as waiting.
pub fn unrepresented_waiting_key(
    waiting: Option<crate::queue_state::Waiting>, key: (usize, usize), start: usize, end: usize,
    retained: &BTreeSet<(usize, usize)>, queued: &BTreeMap<(usize, usize), usize>,
    ahead: &BTreeSet<(usize, usize)>,
) -> bool {
    key.1 >= start && key.1 < end
        && waiting.is_some_and(|w| w.chapter == key.0 && (w.start..w.end).contains(&key.1))
        && !retained.contains(&key) && !queued.contains_key(&key) && !ahead.contains(&key)
}

/// Count distinct sentence keys for a single chapter and speakable range.
pub fn count_keys_in_range(keys: &BTreeSet<(usize, usize)>, chapter: usize, start: usize, end: usize) -> usize {
    if start >= end { return 0; }
    keys.range((chapter, start)..(chapter, end)).count()
}

/// Handoff can contain multiple chunks for a sentence; count sentences, not chunks.
#[cfg(any(test, feature = "diagnostic-queue-audit"))]
pub fn count_queued_in_range(queued: &BTreeMap<(usize, usize), usize>, chapter: usize, start: usize, end: usize) -> usize {
    if start >= end { return 0; }
    queued.range((chapter, start)..(chapter, end)).count()
}

pub struct Input<'a> {
    pub chapter: usize,
    pub total: usize,
    pub before: usize,
    pub current: usize,
    pub aligned_retained: &'a BTreeSet<(usize, usize)>,
    pub retained: &'a BTreeSet<(usize, usize)>,
    pub saved: &'a BTreeSet<(usize, usize)>,
    pub queue: &'a QueueState,
    pub ahead: &'a BTreeSet<(usize, usize)>,
    pub fully_submitted: &'a BTreeSet<(usize, usize)>,
    pub preparing: Option<usize>,
    /// Stopped preloader attempts that did not produce a retained entry.
    pub unavailable: &'a BTreeSet<usize>,
    pub oversized: &'a BTreeSet<usize>,
    /// The retained inventory has not yet been checked for this session.
    pub checking_retained: bool,
    /// Sorted, disjoint ranges of scheduled sentences.
    pub waiting: &'a [Range<usize>],
    /// Sorted, disjoint ranges of completed preparation, including audio
    /// that has since left the cache.
    pub prepared_history: &'a [Range<usize>],
}

impl Input<'_> {
    /// Audio readiness independent of the playhead's position on the rail.
    pub fn audio_state_at(&self, index: usize) -> State {
        let key = (self.chapter, index);
        if self.queue.unspoken.contains(&key) { State::Unavailable }
        else if self.queue.fully_buffered(&key, self.fully_submitted) {
            if self.queue.aligned_queued.contains(&key) || self.aligned_retained.contains(&key) {
                State::Aligned
            } else {
                State::Queued
            }
        } else if self.ahead.contains(&key) { State::PartlySent }
        else if self.aligned_retained.contains(&key) { State::Aligned }
        else if self.retained.contains(&key) { State::Retained }
        else if self.saved.contains(&key) { State::Saved }
        else if self.preparing == Some(index) || self.queue.queued.contains_key(&key) { State::Preparing }
        else if self.waiting.get(self.waiting.partition_point(|range| range.end <= index))
            .is_some_and(|range| range.contains(&index)) { State::Waiting }
        else if self.unavailable.contains(&index) { State::Unavailable }
        else if self.oversized.contains(&index) { State::Oversized }
        else if self.checking_retained { State::Checking }
        else if self.prepared_history.get(self.prepared_history.partition_point(|range| range.end <= index))
            .is_some_and(|range| range.contains(&index)) { State::PreparedEarlier }
        else { State::Pending }
    }
}

pub fn runs(input: &Input<'_>) -> Vec<Run> {
    if input.total == 0 { return Vec::new(); }
    // All states before the playhead paint as passed, even if audio for
    // those sentences still occupies the cache.
    let before = input.before.min(input.total);
    let played = Run { range: 0..before, state: State::Played };
    if before == input.total { return vec![played]; }
    let unplayed = before..input.total;
    let chapter_tail = (input.chapter, before)..(input.chapter, input.total);
    let mut boundaries = vec![before, input.total];
    if unplayed.contains(&input.current) {
        boundaries.extend([input.current, input.current + 1]);
    }
    for set in [input.aligned_retained, input.retained, input.saved, input.ahead, input.fully_submitted] {
        for &(_, index) in set.range(chapter_tail.clone()) {
            boundaries.push(index);
            boundaries.push(index + 1);
        }
    }
    for &(_, index) in input.queue.unspoken.range(chapter_tail.clone()) {
        boundaries.extend([index, index + 1]);
    }
    for (&(_, index), _) in input.queue.queued.range(chapter_tail) {
        boundaries.push(index);
        boundaries.push(index + 1);
    }
    if let Some(index) = input.preparing.filter(|index| unplayed.contains(index)) {
        boundaries.extend([index, index + 1]);
    }
    for set in [input.unavailable, input.oversized] {
        for &index in set.range(unplayed.clone()) {
            boundaries.extend([index, index + 1]);
        }
    }
    for ranges in [input.waiting, input.prepared_history] {
        let first = ranges.partition_point(|range| range.end <= before);
        for range in &ranges[first..] {
            if range.start >= input.total { break; }
            boundaries.extend([range.start.max(before), range.end.min(input.total)]);
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    let mut result: Vec<Run> = Vec::new();
    if before > 0 { result.push(played); }
    for pair in boundaries.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if start == end { continue; }
        let state = if start == input.current && !input.oversized.contains(&start)
            && !input.queue.unspoken.contains(&(input.chapter, start)) { State::Current }
            else { input.audio_state_at(start) };
        if let Some(last) = result.last_mut().filter(|last| last.state == state && last.range.end == start) {
            last.range.end = end;
        } else {
            result.push(Run { range: start..end, state });
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summary_distinguishes_unknown_queue_from_known_empty_queue() {
        assert_eq!(summary(2, 8, true, true, false, 0, 0), "Sentence 2/8 · checking audio");
        assert_eq!(summary(2, 8, true, false, false, 0, 0), "Sentence 2/8 · 0 queued");
        assert_eq!(summary(2, 8, true, false, false, 3, 0), "Sentence 2/8 · 3 queued");
        assert_eq!(summary(2, 8, false, false, true, 0, 4), "Sentence 2/8 · 4 prepared");
        assert_eq!(summary(2, 8, false, false, false, 0, 0), "Sentence 2 of 8");
    }
    #[test]
    fn queue_summary_keeps_handoff_and_submitted_ahead_separate() {
        assert_eq!(queue_summary(0, 0, 2), "0 queued · 2 sent ahead");
        assert_eq!(queue_summary(0, 3, 2), "3 queued · 2 sent ahead");
        assert_eq!(queue_summary(8, 3, 2), "8 to prepare · 3 queued · 2 sent ahead");
        assert_eq!(queue_visual_lines(8, 3, 2, None), ("8 to prepare · 3 queued".into(), Some("2 sent ahead".into())));
        assert_eq!(queue_visual_lines(8, 3, 0, None), ("8 to prepare · 3 queued".into(), None));
        assert_eq!(queue_visual_lines(0, 3, 2, None), ("3 queued · 2 sent ahead".into(), None));
        assert_eq!(queue_visual_lines(0, 3, 0, Some(5)), ("3 queued · 5 ready ahead".into(), None));
        assert_eq!(queue_visual_lines(0, 0, 0, Some(0)), ("0 queued · 0 ready ahead".into(), None));
        assert_eq!(compact_queue_labels(8, 3, 2), ["8 to prepare", "3 queued", "2 sent"]);
        assert_eq!(compact_queue_labels(1024, 0, 0), ["1024 to prepare", "0 queued", "0 sent"]);
    }
    #[test]
    fn pinned_queue_shows_unknown_inventory_without_fabricating_counts() {
        assert_eq!(pinned_queue_status(true, true, 8, 3, 2).as_deref(), Some("Checking saved audio…"));
        assert_eq!(pinned_queue_status(true, false, 8, 3, 2).as_deref(), Some("8 to prepare · 3 queued · 2 sent ahead"));
        assert_eq!(pinned_queue_status(false, true, 8, 3, 2), None);
    }

    #[test]
    fn stopped_preload_pins_only_known_outstanding_work_and_capacity() {
        assert_eq!(stopped_preload_visual(0, false), None);
        assert_eq!(stopped_preload_visual(5, false), Some(("5 to prepare".into(), None)));
        let guidance = "Audio cache full · Play or seek ahead";
        assert_eq!(stopped_preload_visual(5, true), Some(("5 to prepare".into(), Some(guidance.into()))));
        assert_eq!(stopped_preload_visual(0, true), Some((guidance.into(), None)));
    }
    #[test]
    fn slider_description_exposes_progress_and_only_known_queue_counts() {
        assert_eq!(slider_description("Position 20% · Sentence 2/10", Some("3 queued · 1 sent ahead"),
            Some("Prepared so far 5/10 · Book left: ~25s"), Some("To prepare: 2"), Some("Preparing sentence 8 · speech")),
            "Position 20% · Sentence 2/10. 3 queued · 1 sent ahead. Prepared so far 5/10 · Book left: ~25s. To prepare: 2. Preparing sentence 8 · speech");
        assert_eq!(slider_description("Sentence 2/10 · checking audio", None, Some("Prepared so far 4/10"), None, None),
            "Sentence 2/10 · checking audio. Prepared so far 4/10");
        assert_eq!(slider_description("Seek 3 of 10 · Queued", None, None, None, None), "Seek 3 of 10 · Queued");
    }
    #[test]
    fn compact_audio_summary_distinguishes_nearby_audio_from_chapter_coverage() {
        assert_eq!(compact_audio_status(5, 10, Some(3), false), "TTS 5/10 · 3 ready");
        assert_eq!(compact_audio_status(0, 10, Some(0), false), "TTS 0/10 · 0 ready");
        assert_eq!(compact_audio_status(5, 10, Some(2), true), "TTS 5/10 · 2 ready ahead");
        assert_eq!(compact_audio_status(5, 10, None, true), "TTS 5/10");
    }
    #[test]
    fn preparation_status_omits_empty_work_but_keeps_actionable_details() {
        assert_eq!(preload_waiting_status(0, None, 0, 0, false, false), None);
        assert_eq!(preload_waiting_status(0, Some(3), 0, 0, false, false).as_deref(), Some("Preparing sentence 4"));
        assert_eq!(preload_waiting_status(2, None, 0, 1, true, true).as_deref(), Some(
            "To prepare: 2 · 1 not prepared from here · temporary audio cache full; play or move forward to prepare more · waiting for word timing"));
        assert_eq!(preload_waiting_status(0, None, 2, 1, false, false).as_deref(), Some("1 not prepared from here · 2 not prepared earlier"));
    }
    #[test]
    fn failure_counts_follow_the_selected_speakable_range() {
        let failed = BTreeSet::from([0, 1, 3, 5, 8]);
        assert_eq!(failure_counts(&failed, 1, 3, 8), (1, 2));
        assert_eq!(failure_counts(&failed, 1, 1, 8), (0, 3));
        assert_eq!(failure_counts(&failed, 1, 9, 8), (3, 0));
        assert_eq!(failure_counts(&failed, 3, 0, 3), (0, 0));
    }
    #[test]
    fn preparation_label_describes_sentence_and_phase() {
        use crate::queue_state::PreparationPhase::{Speech, WordTiming};
        assert_eq!(preparation_label(Some(0), Speech), "Preparing sentence 1 · speech");
        assert_eq!(preparation_label(Some(3), WordTiming), "Preparing sentence 4 · word timing");
        assert_eq!(preparation_label(None, WordTiming), "Preparing word timing");
        assert_eq!(chapter_preparation_label(1, Speech), "Preparing chapter 2 · speech");
        assert_eq!(chapter_preparation_label(2, WordTiming), "Preparing chapter 3 · word timing");
    }
    #[test]
    fn queued_count_excludes_non_speakable_heading_and_clips_chapter_end() {
        let scheduled = [0..3, 5..8];
        assert_eq!(count_waiting_in_range(&scheduled, 1, 7), 4);
        assert_eq!(count_waiting_in_range(&scheduled, 0, 8), 6);
        assert_eq!(count_waiting_in_range(&scheduled, 8, 8), 0);
        assert_eq!(count_waiting_in_range(&[], 1, 7), 0);
    }
    #[test]
    fn waiting_count_excludes_overlapping_cached_and_handoff_sentences() {
        let waiting = Some(crate::queue_state::Waiting { chapter: 2, start: 0, end: 8 });
        let retained = BTreeSet::from([(2, 0), (2, 2), (2, 3), (3, 4)]);
        let queued = BTreeMap::from([((2, 3), 2), ((2, 4), 1), ((3, 5), 1)]);
        let ahead = BTreeSet::from([(2, 4), (2, 5), (2, 8)]);
        assert_eq!(count_unprepared_waiting(waiting, 2, 1, 7, &retained, &queued, &ahead), 2);
        assert_eq!(count_unprepared_waiting(waiting, 3, 0, 8, &retained, &queued, &ahead), 0);
        assert_eq!(count_unprepared_waiting(None, 2, 0, 8, &retained, &queued, &ahead), 0);
        assert_eq!(count_unprepared_waiting(waiting, 2, 7, 7, &retained, &queued, &ahead), 0);
    }
    #[test]
    fn active_preload_only_reduces_waiting_when_it_was_counted_there() {
        let waiting = Some(crate::queue_state::Waiting { chapter: 2, start: 1, end: 5 });
        let retained = BTreeSet::from([(2, 2)]);
        let queued = BTreeMap::from([((2, 3), 1)]);
        let ahead = BTreeSet::from([(2, 4)]);
        let counted = |key| unrepresented_waiting_key(waiting, key, 1, 5, &retained, &queued, &ahead);
        assert!(counted((2, 1)));
        for key in [(2, 0), (2, 2), (2, 3), (2, 4), (2, 5), (3, 1)] { assert!(!counted(key)); }
        assert!(!unrepresented_waiting_key(None, (2, 1), 1, 5, &retained, &queued, &ahead));
    }
    #[test]
    fn waiting_count_matches_a_set_union_for_all_small_overlap_patterns() {
        let waiting = Some(crate::queue_state::Waiting { chapter: 0, start: 0, end: 4 });
        for a in 0u8..16 {
            for b in 0u8..16 {
                for c in 0u8..16 {
                    let retained = (0..4).filter(|i| a & (1 << i) != 0).map(|i| (0, i)).collect();
                    let queued = (0..4).filter(|i| b & (1 << i) != 0).map(|i| ((0, i), 1)).collect();
                    let ahead = (0..4).filter(|i| c & (1 << i) != 0).map(|i| (0, i)).collect();
                    let expected = 4 - (a | b | c).count_ones() as usize;
                    assert_eq!(count_unprepared_waiting(waiting, 0, 0, 4, &retained, &queued, &ahead), expected);
                }
            }
        }
    }
    #[test]
    fn handoff_counts_exclude_heading_other_chapters_and_chunk_multiplicity() {
        let keys = BTreeSet::from([(1, 0), (1, 1), (1, 2), (1, 4), (2, 1)]);
        let queued = BTreeMap::from([((1, 0), 2), ((1, 1), 4), ((1, 2), 1), ((1, 4), 1), ((2, 1), 3)]);
        assert_eq!(count_keys_in_range(&keys, 1, 1, 4), 2);
        assert_eq!(count_queued_in_range(&queued, 1, 1, 4), 2);
        assert_eq!(count_keys_in_range(&keys, 2, 0, 4), 1);
        assert_eq!(count_queued_in_range(&queued, 2, 0, 4), 1);
        assert_eq!(count_keys_in_range(&keys, 1, 4, 4), 0);
        assert_eq!(count_queued_in_range(&queued, 1, 5, 4), 0);
    }
    #[test]
    fn isolated_states_are_exact_even_in_long_chapters() {
        let empty = BTreeSet::new();
        let retained = BTreeSet::from([(2, 62)]);
        let mut queue = QueueState::default();
        for key in [(2, 60), (2, 61), (9, 75)] { queue.queueing_whole(key, true, true); }
        queue.queueing_whole((2, 63), false, false);
        let input = Input { chapter: 2, total: 1000, before: 50, current: 50,
            aligned_retained: &empty, retained: &retained, saved: &BTreeSet::new(), queue: &queue, ahead: &empty, fully_submitted: &empty,
            preparing: Some(64), unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false, waiting: &[65..80], prepared_history: &[] };
        assert_eq!(runs(&input), vec![
            Run { range: 0..50, state: State::Played }, Run { range: 50..51, state: State::Current },
            Run { range: 51..60, state: State::Pending }, Run { range: 60..62, state: State::Aligned },
            Run { range: 62..63, state: State::Retained }, Run { range: 63..64, state: State::Queued },
            Run { range: 64..65, state: State::Preparing }, Run { range: 65..80, state: State::Waiting },
            Run { range: 80..1000, state: State::Pending },
        ]);
    }
    #[test]
    fn seek_preview_uses_the_same_prioritized_runs_as_the_painted_track() {
        let empty = BTreeSet::new();
        let retained = BTreeSet::from([(0, 2), (0, 3)]);
        let mut queue = QueueState::default();
        queue.queueing_whole((0, 2), true, true);
        queue.queueing_whole((0, 4), false, false);
        let input = Input { chapter: 0, total: 8, before: 1, current: 1,
            aligned_retained: &empty, retained: &retained, saved: &BTreeSet::new(), queue: &queue, ahead: &empty, fully_submitted: &empty,
            preparing: Some(5), unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false, waiting: &[6..7], prepared_history: &[] };
        let track = runs(&input);
        assert_eq!((0..8).map(|index| state_at(&track, index)).collect::<Vec<_>>(),
            vec![Some(State::Played), Some(State::Current), Some(State::Aligned), Some(State::Retained),
                 Some(State::Queued), Some(State::Preparing), Some(State::Waiting), Some(State::Pending)]);
        assert_eq!(state_at(&track, 8), None);
        assert_eq!(state_at(&[], 0), None);
        // Aligned, retained and queued speech counts; preparing and waiting do not.
        assert_eq!((ready_from(&track, 2, |range| range.len()), ready_from(&track, 4, |range| range.len()), ready_from(&track, 5, |range| range.len())), (3, 1, 0));
    }
    #[test]
    fn priority_and_completion_preserve_exact_coverage() {
        let all = BTreeSet::from([(0, 1), (0, 2), (0, 3)]);
        let queue = QueueState::default();
        let input = Input { chapter: 0, total: 4, before: 2, current: 2,
            aligned_retained: &all, retained: &all, saved: &BTreeSet::new(), queue: &queue, ahead: &all, fully_submitted: &all,
            preparing: Some(2), unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false, waiting: &[0..4], prepared_history: &[] };
        assert_eq!(runs(&input), vec![Run { range: 0..2, state: State::Played },
            Run { range: 2..3, state: State::Current }, Run { range: 3..4, state: State::Aligned }]);
        let complete = Input { before: 4, ..input };
        assert_eq!(runs(&complete), vec![Run { range: 0..4, state: State::Played }]);
    }
    #[test]
    fn range_crossing_the_playhead_preserves_the_unplayed_tail() {
        let empty = BTreeSet::new();
        let input = Input { chapter: 0, total: 1_000, before: 992, current: 991,
            aligned_retained: &empty, retained: &BTreeSet::from([(0, 991), (0, 999)]),
            saved: &BTreeSet::from([(0, 990), (0, 994), (0, 999), (1, 992)]),
            queue: &QueueState::default(), ahead: &empty, fully_submitted: &empty, preparing: None, unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(),
            checking_retained: false, waiting: &[15..16, 990..994], prepared_history: &[12..20, 990..996] };
        assert_eq!(runs(&input), vec![
            Run { range: 0..992, state: State::Played }, Run { range: 992..994, state: State::Waiting },
            Run { range: 994..995, state: State::Saved }, Run { range: 995..996, state: State::PreparedEarlier },
            Run { range: 996..999, state: State::Pending },
            Run { range: 999..1000, state: State::Retained },
        ]);
    }
    #[test]
    fn disjoint_waiting_ranges_do_not_fill_unplanned_gaps() {
        let empty = BTreeSet::new();
        let queue = QueueState::default();
        let input = Input { chapter: 0, total: 10, before: 0, current: 0,
            aligned_retained: &empty, retained: &empty, saved: &BTreeSet::new(), queue: &queue, ahead: &empty, fully_submitted: &empty,
            preparing: Some(4), unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false, waiting: &[1..3, 5..7, 9..10], prepared_history: &[] };
        let track = runs(&input);
        assert_eq!(state_at(&track, 2), Some(State::Waiting));
        assert_eq!(state_at(&track, 3), Some(State::Pending));
        assert_eq!(state_at(&track, 4), Some(State::Preparing));
        assert_eq!(state_at(&track, 5), Some(State::Waiting));
        assert_eq!(state_at(&track, 8), Some(State::Pending));
        assert_eq!(state_at(&track, 9), Some(State::Waiting));
    }
    #[test]
    fn retained_alignment_is_aligned_while_model_only_cache_is_retained() {
        let empty = BTreeSet::new();
        let queue = QueueState::default();
        let retained = BTreeSet::from([(0, 2), (0, 3)]);
        let aligned = BTreeSet::from([(0, 2)]);
        let input = Input { chapter: 0, total: 5, before: 0, current: 0,
            aligned_retained: &aligned, retained: &retained, saved: &BTreeSet::new(), queue: &queue, ahead: &empty, fully_submitted: &empty, preparing: None, unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false, waiting: &[], prepared_history: &[] };
        let track = runs(&input);
        assert_eq!(state_at(&track, 2), Some(State::Aligned));
        assert_eq!(state_at(&track, 3), Some(State::Retained));
    }
    #[test]
    fn selected_sentence_preserves_position_and_exposes_audio_readiness() {
        let empty = BTreeSet::new();
        let queue = QueueState::default();
        let mut input = Input {
            chapter: 0, total: 4, before: 2, current: 2,
            aligned_retained: &empty, retained: &empty, saved: &empty, queue: &queue,
            ahead: &empty, fully_submitted: &empty, preparing: Some(2),
            unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(),
            checking_retained: false, waiting: &[3..4], prepared_history: &[],
        };
        assert_eq!(state_at(&runs(&input), 2), Some(State::Current));
        assert_eq!(input.audio_state_at(2), State::Preparing);

        let retained = BTreeSet::from([(0, 2)]);
        input.preparing = None;
        input.retained = &retained;
        assert_eq!(state_at(&runs(&input), 2), Some(State::Current));
        assert_eq!(input.audio_state_at(2), State::Retained);
    }
    #[test]
    fn unavailable_is_distinct_and_loses_priority_to_retries_and_retained_audio() {
        let empty = BTreeSet::new();
        let queue = QueueState::default();
        let retained = BTreeSet::from([(0, 3)]);
        let unavailable = BTreeSet::from([2, 3, 4, 5]);
        let input = Input { chapter: 0, total: 7, before: 0, current: 0,
            aligned_retained: &empty, retained: &retained, saved: &BTreeSet::new(),
            queue: &queue, ahead: &empty, fully_submitted: &empty, preparing: Some(4), unavailable: &unavailable, oversized: &BTreeSet::new(),
            checking_retained: false, waiting: &[5..6], prepared_history: &[] };
        let track = runs(&input);
        assert_eq!(state_at(&track, 1), Some(State::Pending));
        assert_eq!(state_at(&track, 2), Some(State::Unavailable));
        assert_eq!(state_at(&track, 3), Some(State::Retained));
        assert_eq!(state_at(&track, 4), Some(State::Preparing));
        assert_eq!(state_at(&track, 5), Some(State::Waiting));
        assert_eq!(State::Unavailable.seek_label(), "Could not prepare");
    }
    #[test]
    fn handoff_track_distinguishes_model_timing_from_alignment() {
        let mut queue = crate::queue_state::QueueState::default();
        queue.queueing_whole((0, 1), true, false);
        queue.queueing_whole((0, 2), true, true);
        let empty = BTreeSet::new();
        let track = runs(&Input { chapter: 0, total: 4, before: 0, current: 0,
            aligned_retained: &empty, retained: &empty, saved: &BTreeSet::new(),
            queue: &queue, ahead: &empty, fully_submitted: &empty, preparing: None, unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false, waiting: &[], prepared_history: &[] });
        assert_eq!(state_at(&track, 1), Some(State::Queued));
        assert_eq!(state_at(&track, 2), Some(State::Aligned));
        assert_eq!(State::Aligned.seek_label(), "ASR Ready");
    }
    #[test]
    fn partly_sent_audio_agrees_with_the_footer_after_cache_and_handoff_overlap() {
        let mut queue = QueueState::default();
        queue.queueing((0, 1));
        queue.queueing_whole((0, 3), false, false);
        let retained = BTreeSet::from([(0, 1)]);
        let ahead = BTreeSet::from([(0, 1), (0, 2), (0, 3)]);
        let fully_submitted = BTreeSet::from([(0, 2)]);
        let track = runs(&Input { chapter: 0, total: 5, before: 0, current: 0,
            aligned_retained: &retained, retained: &retained, saved: &BTreeSet::new(), queue: &queue, ahead: &ahead, fully_submitted: &fully_submitted,
            preparing: Some(1), unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(),
            checking_retained: false, waiting: &[], prepared_history: &[] });
        assert_eq!(state_at(&track, 1).map(State::seek_label), Some("Partly sent"));
        assert_eq!(state_at(&track, 2).map(State::seek_label), Some("Queued"));
        assert_eq!(state_at(&track, 3).map(State::seek_label), Some("Queued"));
        assert_eq!(queue.buffered_counts(0, 1..5, &ahead, &fully_submitted), (2, 1));
    }
    #[test]
    fn unknown_inventory_is_checking_without_hiding_known_states() {
        let empty = BTreeSet::new();
        let mut queue = QueueState::default();
        queue.queueing_whole((0, 2), false, false);
        let input = Input { chapter: 0, total: 5, before: 0, current: 0,
            aligned_retained: &empty, retained: &empty, saved: &BTreeSet::new(),
            queue: &queue, ahead: &empty, fully_submitted: &empty, preparing: Some(3), unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: true, waiting: &[], prepared_history: &[] };
        let track = runs(&input);
        assert_eq!(state_at(&track, 1), Some(State::Checking));
        assert_eq!(state_at(&track, 2), Some(State::Queued));
        assert_eq!(state_at(&track, 3), Some(State::Preparing));
        assert_eq!(State::Checking.seek_label(), "Checking audio");
        assert_eq!(state_at(&runs(&Input { checking_retained: false, ..input }), 1), Some(State::Pending));
    }
    #[test]
    fn large_uniform_chapter_produces_only_a_few_runs() {
        let empty = BTreeSet::new();
        let queue = QueueState::default();
        let input = Input { chapter: 0, total: 1_000_000, before: 0, current: 0,
            aligned_retained: &empty, retained: &empty, saved: &BTreeSet::new(), queue: &queue, ahead: &empty, fully_submitted: &empty,
            preparing: None, unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false, waiting: &[], prepared_history: &[] };
        assert_eq!(runs(&input).len(), 2);
        assert_eq!(runs(&Input { total: 0, ..input }), Vec::<Run>::new());
    }

    #[test]
    fn a_sentence_that_could_not_be_spoken_stays_unavailable_until_it_has_passed() {
        let empty = BTreeSet::new();
        let mut queue = QueueState::default();
        queue.queueing_whole((0, 1), false, false);
        queue.mark_unspoken((0, 2));
        queue.queueing((0, 2));
        queue.mark_unspoken((1, 3));
        let submitted = BTreeSet::from([(0, 2)]);
        let track = |before, current, queue: &QueueState, sent: &BTreeSet<(usize, usize)>| runs(&Input {
            chapter: 0, total: 5, before, current, aligned_retained: &empty, retained: &empty, saved: &empty, queue,
            ahead: sent, fully_submitted: sent, preparing: None, unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(),
            checking_retained: false, waiting: &[], prepared_history: &[] });
        let ahead = track(0, 0, &queue, &empty);
        assert_eq!(state_at(&ahead, 1), Some(State::Queued));
        assert_eq!(state_at(&ahead, 2), Some(State::Unavailable));
        assert_eq!(state_at(&ahead, 3), Some(State::Pending));
        queue.delivered((0, 2));
        assert_eq!(state_at(&track(1, 1, &queue, &submitted), 2), Some(State::Unavailable));
        assert_eq!(state_at(&track(2, 2, &queue, &submitted), 2), Some(State::Unavailable));
        assert_eq!(state_at(&track(3, 3, &queue, &submitted), 2), Some(State::Played));
        assert_eq!(state_at(&track(3, 3, &queue, &submitted), 3), Some(State::Current));
    }

    #[test]
    fn overlapping_queue_states_match_per_sentence_reference() {
        // Exercise combinations that can occur while a partially generated
        // sentence is simultaneously cached, queued, or submitted. The
        // reference examines each sentence independently of run boundaries.
        let mut seed = 0x6432_9b8d_u32;
        for _ in 0..2048 {
            let mut next = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); seed };
            let total = 12;
            let before = (next() as usize) % (total + 1);
            let current = (next() as usize) % total;
            let preparing = Some((next() as usize) % total);
            let checking = next() & 0x8000_0000 != 0;
            let mut aligned = BTreeSet::new();
            let mut retained = BTreeSet::new();
            let mut queue = QueueState::default();
            let mut ahead = BTreeSet::new();
            let mut fully_submitted = BTreeSet::new();
            let mut unavailable = BTreeSet::new();
            let mut waiting = Vec::new();
            let mut history = Vec::new();
            for i in 0..total {
                let flags = next() >> 16;
                if flags & 2 != 0 { aligned.insert((0, i)); }
                if flags & 4 != 0 { retained.insert((0, i)); }
                if flags & 1 != 0 { queue.queueing_whole((0, i), true, flags & 256 != 0); }
                else if flags & 8 != 0 { queue.queueing((0, i)); }
                if flags & 512 != 0 { fully_submitted.insert((0, i)); }
                if flags & 16 != 0 { ahead.insert((0, i)); }
                if flags & 32 != 0 { unavailable.insert(i); }
                if flags & 64 != 0 { waiting.push(i..i + 1); }
                if flags & 128 != 0 { history.push(i..i + 1); }
            }
            let input = Input { chapter: 0, total, before, current,
                aligned_retained: &aligned, retained: &retained, saved: &BTreeSet::new(), queue: &queue, ahead: &ahead, fully_submitted: &fully_submitted,
                preparing, unavailable: &unavailable, oversized: &BTreeSet::new(), checking_retained: checking, waiting: &waiting, prepared_history: &history };
            let track = runs(&input);
            for i in 0..total {
                let expected = if i < before { State::Played }
                    else if i == current { State::Current }
                    else if queue.whole_queued.contains(&(0, i)) || fully_submitted.contains(&(0, i)) {
                        if queue.aligned_queued.contains(&(0, i)) || aligned.contains(&(0, i)) { State::Aligned }
                        else { State::Queued }
                    }
                    else if ahead.contains(&(0, i)) { State::PartlySent }
                    else if aligned.contains(&(0, i)) { State::Aligned }
                    else if retained.contains(&(0, i)) { State::Retained }
                    else if preparing == Some(i) || queue.queued.contains_key(&(0, i)) { State::Preparing }
                    else if waiting.iter().any(|range| range.contains(&i)) { State::Waiting }
                    else if unavailable.contains(&i) { State::Unavailable }
                    else if checking { State::Checking }
                    else if history.iter().any(|range| range.contains(&i)) { State::PreparedEarlier }
                    else { State::Pending };
                assert_eq!(state_at(&track, i), Some(expected), "sentence {i}");
            }
            assert_eq!(state_at(&track, total), None);
        }
    }
}
