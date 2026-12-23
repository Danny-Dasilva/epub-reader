//! Map a chapter track position to a sentence without losing long chapters.
use std::ops::Range;

/// A chapter's timeline without the sentences that are not read out: a hidden
/// title, notes and other silent text. Stored sentence indexes stay unchanged;
/// only track coordinates are shifted.
#[derive(Clone)]
pub struct TimelineSpan { start: usize, end: usize, spoken_before: Option<std::sync::Arc<[u32]>> }

impl TimelineSpan {
    pub fn new(total: usize, hidden_prefix: usize) -> Self {
        Self { start: hidden_prefix.min(total), end: total, spoken_before: None }
    }
    /// `spoken_before` comes from `SpeechIndex`. Without it, only a title is hidden.
    pub fn spoken(total: usize, hidden_prefix: usize, spoken_before: Option<std::sync::Arc<[u32]>>) -> Self {
        Self { spoken_before: spoken_before.filter(|counts| counts.len() == total + 1), ..Self::new(total, hidden_prefix) }
    }
    pub fn len(&self) -> usize {
        self.spoken_before.as_ref().map_or(self.end - self.start, |counts| counts[self.end] as usize)
    }
    /// Track sentences before a stored one.
    pub fn passed(&self, source: usize) -> usize {
        match &self.spoken_before {
            Some(counts) => counts[source.min(self.end)] as usize,
            None => source.max(self.start).min(self.end) - self.start,
        }
    }
    pub fn display_index(&self, source: usize) -> Option<usize> {
        self.len().checked_sub(1).map(|last| self.passed(source).min(last))
    }
    pub fn source_index(&self, display: usize) -> Option<usize> {
        (display < self.len()).then(|| match &self.spoken_before {
            Some(counts) => counts.partition_point(|count| *count as usize <= display) - 1,
            None => self.start + display,
        })
    }
    pub fn display_range(&self, source: Range<usize>) -> Option<Range<usize>> {
        let (start, end) = (self.passed(source.start), self.passed(source.end));
        (start < end).then_some(start..end)
    }
}
pub fn sentence_at_fraction(fraction: f32, total: usize) -> Option<usize> {
    if total == 0 || !fraction.is_finite() { return None; }
    let index = (fraction.clamp(0.0, 1.0) as f64 * total as f64).floor() as usize;
    Some(index.min(total - 1))
}

/// Map the one-based value exposed by the accessible slider to a sentence.
pub fn sentence_at_accessible_value(value: f64, total: usize) -> Option<usize> {
    if total == 0 || !value.is_finite() { return None; }
    Some((value.round().clamp(1.0, total as f64) as usize).saturating_sub(1))
}

/// Standard slider keys act in visible coordinates and return a stored index.
pub fn keyboard_seek_target(key: &str, current: usize, span: &TimelineSpan) -> Option<usize> {
    let last = span.len().checked_sub(1)?;
    let current = span.display_index(current)?;
    let target = match key {
        "right" | "up" => current.saturating_add(1).min(last),
        "left" | "down" => current.saturating_sub(1),
        "home" => 0,
        "end" => last,
        _ => return None,
    };
    span.source_index(target)
}

/// Expose the same one-based sentence as the track marker during a drag.
/// When the gesture ends or is cancelled, the current sentence is shown again.
pub fn committed_accessible_value(current: usize, total: usize) -> Option<f64> {
    let last = total.checked_sub(1)?;
    Some((current.min(last) + 1) as f64)
}

/// Position of the chapter marker in visible track coordinates. A completed
/// sentence sits at its trailing boundary. A seek target uses its center.
pub fn marker_fraction(sentence: usize, total: usize, completed: bool) -> Option<f32> {
    if total == 0 { return None; }
    let index = sentence.min(total - 1);
    let offset = if completed { 1.0 } else { 0.5 };
    Some(((index as f64 + offset) / total as f64) as f32)
}

/// The web reader's approximate 15-second skip moves four sentences and
/// stays within the current chapter. It does not seek by audio timestamp.
pub fn approximate_fifteen_second_skip(current: usize, total: usize, forward: bool) -> Option<usize> {
    let last = total.checked_sub(1)?;
    let current = current.min(last);
    Some(if forward { current.saturating_add(4).min(last) } else { current.saturating_sub(4) })
}

/// Apply the web's four-sentence skip in visible track coordinates, then
/// return the original stored index for playback and persistence.
pub fn approximate_skip_in_span(current: usize, span: &TimelineSpan, forward: bool) -> Option<usize> {
    let current = span.display_index(current)?;
    approximate_fifteen_second_skip(current, span.len(), forward)
        .and_then(|target| span.source_index(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_sentences_take_no_room_on_the_track() {
        // A hidden title, two sentences, a two-sentence note, a sentence, a closing note.
        let span = TimelineSpan::spoken(7, 1, Some(vec![0, 0, 1, 2, 2, 2, 3, 3].into()));
        assert_eq!(span.len(), 3);
        assert_eq!([0, 1, 2, 3, 4, 5, 6].map(|index| span.display_index(index).unwrap()), [0, 0, 1, 2, 2, 2, 2]);
        assert_eq!([0, 1, 2, 3].map(|index| span.source_index(index)), [Some(1), Some(2), Some(5), None]);
        assert_eq!(span.display_range(2..6), Some(1..3));
        assert_eq!(span.display_range(3..5), None);
        assert_eq!(keyboard_seek_target("end", 0, &span), Some(5));
        assert_eq!(approximate_skip_in_span(2, &span, false), Some(1));
        assert_eq!((span.passed(2), span.passed(7)), (1, 3));
    }

    #[test]
    fn maps_edges_and_long_chapters() {
        assert_eq!(sentence_at_fraction(0.0, 1000), Some(0));
        assert_eq!(sentence_at_fraction(0.5, 1000), Some(500));
        assert_eq!(sentence_at_fraction(1.0, 1000), Some(999));
        assert_eq!(sentence_at_fraction(-1.0, 3), Some(0));
        assert_eq!(sentence_at_fraction(2.0, 3), Some(2));
    }
    #[test]
    fn rejects_invalid_input() {
        assert_eq!(sentence_at_fraction(0.5, 0), None);
        assert_eq!(sentence_at_fraction(f32::NAN, 2), None);
        assert_eq!(sentence_at_fraction(f32::INFINITY, 2), None);
    }
    #[test]
    fn accessible_values_are_one_based_bounded_and_finite() {
        assert_eq!(sentence_at_accessible_value(1.0, 4), Some(0));
        assert_eq!(sentence_at_accessible_value(2.6, 4), Some(2));
        assert_eq!(sentence_at_accessible_value(-10.0, 4), Some(0));
        assert_eq!(sentence_at_accessible_value(100.0, 4), Some(3));
        assert_eq!(sentence_at_accessible_value(f64::NAN, 4), None);
        assert_eq!(sentence_at_accessible_value(f64::INFINITY, 4), None);
        assert_eq!(sentence_at_accessible_value(1.0, 0), None);
    }
    #[test]
    fn committed_accessible_value_excludes_hidden_heading() {
        assert_eq!(committed_accessible_value(1, 4), Some(2.0));
        assert_eq!(committed_accessible_value(usize::MAX, 4), Some(4.0));
        assert_eq!(committed_accessible_value(0, 0), None);
        let span = TimelineSpan::new(5, 1);
        let value = committed_accessible_value(span.display_index(4).unwrap(), span.len()).unwrap();
        assert_eq!(sentence_at_accessible_value(value, span.len()).and_then(|v| span.source_index(v)), Some(4));
    }

    #[test]
    fn slider_keys_stay_within_visible_chapter() {
        let span = TimelineSpan::new(5, 1);
        assert_eq!(keyboard_seek_target("home", 3, &span), Some(1));
        assert_eq!(keyboard_seek_target("end", 1, &span), Some(4));
        assert_eq!(keyboard_seek_target("right", 1, &span), Some(2));
        assert_eq!(keyboard_seek_target("up", 4, &span), Some(4));
        assert_eq!(keyboard_seek_target("left", 1, &span), Some(1));
        assert_eq!(keyboard_seek_target("down", 4, &span), Some(3));
        assert_eq!(keyboard_seek_target("enter", 3, &span), None);
        assert_eq!(keyboard_seek_target("end", 0, &TimelineSpan::new(1, 1)), None);
    }
    #[test]
    fn marker_uses_completed_sentence_boundary_without_jump_to_chapter_end() {
        assert_eq!(marker_fraction(1, 4, false), Some(0.375));
        assert_eq!(marker_fraction(1, 4, true), Some(0.5));
        assert_eq!(marker_fraction(3, 4, true), Some(1.0));
        assert_eq!(marker_fraction(2, 4, false), Some(0.625));
        assert_eq!(marker_fraction(usize::MAX, 4, true), Some(1.0));
        assert_eq!(marker_fraction(0, 0, false), None);
    }
    #[test]
    fn hidden_title_is_excluded_from_track_and_seeks_map_to_source() {
        let span = TimelineSpan::new(5, 1);
        assert_eq!(span.len(), 4);
        assert_eq!(span.display_index(0), Some(0));
        assert_eq!(span.display_index(1), Some(0));
        assert_eq!(span.display_index(4), Some(3));
        assert_eq!(span.source_index(0), Some(1));
        assert_eq!(span.source_index(3), Some(4));
        assert_eq!(span.source_index(4), None);
        assert_eq!(span.display_range(0..1), None);
        assert_eq!(span.display_range(0..3), Some(0..2));
        assert_eq!(span.display_range(3..8), Some(2..4));
        let ordinary = TimelineSpan::new(3, 0);
        assert_eq!(ordinary.len(), 3);
        assert_eq!(ordinary.source_index(0), Some(0));
        assert_eq!(ordinary.source_index(2), Some(2));
        assert_eq!(ordinary.display_range(1..3), Some(1..3));
        assert_eq!(TimelineSpan::new(0, 1).display_index(0), None);
    }
    #[test]
    fn estimated_skip_matches_web_and_clamps_within_chapter() {
        assert_eq!(approximate_fifteen_second_skip(5, 20, true), Some(9));
        assert_eq!(approximate_fifteen_second_skip(5, 20, false), Some(1));
        assert_eq!(approximate_fifteen_second_skip(2, 20, false), Some(0));
        assert_eq!(approximate_fifteen_second_skip(19, 20, true), Some(19));
        assert_eq!(approximate_fifteen_second_skip(usize::MAX, 20, true), Some(19));
        assert_eq!(approximate_fifteen_second_skip(0, 0, false), None);
    }
    #[test]
    fn skips_count_visible_sentences_and_never_select_hidden_heading() {
        let span = TimelineSpan::new(10, 1);
        assert_eq!(approximate_skip_in_span(0, &span, true), Some(5));
        assert_eq!(approximate_skip_in_span(1, &span, true), Some(5));
        assert_eq!(approximate_skip_in_span(4, &span, false), Some(1));
        assert_eq!(approximate_skip_in_span(9, &span, true), Some(9));
        assert_eq!(approximate_skip_in_span(0, &TimelineSpan::new(10, 0), true), Some(4));
        assert_eq!(approximate_skip_in_span(0, &TimelineSpan::new(0, 0), true), None);
    }
}
