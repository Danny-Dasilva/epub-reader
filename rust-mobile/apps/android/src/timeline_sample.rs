//! Select visible playback intervals only after the output clock advances.

/// The output clock is a count of presented frames, not the index of the next
/// frame. At zero nothing is confirmed; at a boundary the last presented frame
/// belongs to the previous interval, not a registered-but-unplayed next one.
pub fn at_presented_frame<T>(
    intervals: &[T],
    frame: u64,
    start: impl Fn(&T) -> u64,
    end: impl Fn(&T) -> u64,
) -> Option<&T> {
    let presented = frame.checked_sub(1)?;
    let index = intervals.partition_point(|interval| start(interval) <= presented);
    index
        .checked_sub(1)
        .and_then(|i| intervals.get(i))
        .filter(|interval| presented < end(interval))
}

/// After a confirmed sentence end, a sustained wait can move the chapter
/// control to the next sentence. Keep that selection during pause and resume
/// while the audio clock still points to the preceding sentence's last frame.
pub fn selection_after_boundary(
    presented: usize, selected: Option<usize>, complete: bool, waiting: bool,
    next_in_chapter: impl FnOnce() -> Option<usize>,
) -> usize {
    if !complete || (!waiting && selected.is_none_or(|selected| selected <= presented)) {
        return presented;
    }
    next_in_chapter().filter(|next| waiting || selected == Some(*next)).unwrap_or(presented)
}

/// Only paint a word when it belongs to the sentence currently confirmed by
/// the output clock. Source ranges use chapter-relative UTF-8 byte offsets.
pub fn word_in_presented_sentence(
    word_chapter: usize, word: &std::ops::Range<usize>,
    segment_chapter: Option<usize>, sentence: Option<&std::ops::Range<usize>>,
) -> bool {
    segment_chapter == Some(word_chapter) && sentence.is_some_and(|sentence|
        word.start < word.end && word.start >= sentence.start && word.end <= sentence.end)
}

#[cfg(test)]
mod tests {
    use super::at_presented_frame;

    #[test]
    fn preloaded_timeline_does_not_appear_before_audio_is_presented() {
        // Both a first word and a first segment can start at frame zero.
        // They may be queued before AudioTrack exists, when its clock is 0.
        let intervals = [(0, 100), (150, 200)];
        let sample = |frame| at_presented_frame(&intervals, frame, |i| i.0, |i| i.1).copied();
        assert_eq!(sample(0), None);
        assert_eq!(sample(1), Some((0, 100)));
        assert_eq!(sample(99), Some((0, 100)));
        assert_eq!(sample(100), Some((0, 100)));
        assert_eq!(sample(101), None);
        assert_eq!(sample(149), None);
        assert_eq!(sample(150), None);
        assert_eq!(sample(151), Some((150, 200)));
        assert_eq!(sample(200), Some((150, 200)));
        assert_eq!(sample(201), None);
    }

    #[test]
    fn registered_next_sentence_does_not_appear_at_an_underrun_boundary() {
        let intervals = [(0, 100), (100, 200)];
        let sample = |frame| at_presented_frame(&intervals, frame, |i| i.0, |i| i.1).copied();
        assert_eq!(sample(100), Some((0, 100)));
        assert_eq!(sample(101), Some((100, 200)));
    }

    #[test]
    fn selection_reports_the_next_sentence_during_a_confirmed_wait() {
        use super::selection_after_boundary as select;
        assert_eq!(select(2, Some(2), true, true, || Some(3)), 3);
        assert_eq!(select(2, Some(3), true, false, || Some(3)), 3);
        assert_eq!(select(3, Some(3), false, false, || Some(4)), 3);
        assert_eq!(select(2, Some(2), false, true, || Some(3)), 2);
        assert_eq!(select(2, Some(2), true, false, || Some(3)), 2);
        assert_eq!(select(2, Some(2), true, true, || None), 2);
    }

    #[test]
    fn rejects_words_outside_the_presented_sentence_or_without_a_segment() {
        use super::word_in_presented_sentence as valid;
        let sentence = 10..25;
        assert!(valid(2, &(14..18), Some(2), Some(&sentence)));
        assert!(!valid(2, &(9..12), Some(2), Some(&sentence)));
        assert!(!valid(2, &(23..26), Some(2), Some(&sentence)));
        assert!(!valid(2, &(14..14), Some(2), Some(&sentence)));
        assert!(!valid(2, &(14..18), Some(3), Some(&sentence)));
        assert!(!valid(2, &(14..18), None, Some(&sentence)));
        assert!(!valid(2, &(14..18), Some(2), None));
    }
}
