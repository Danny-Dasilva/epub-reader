//! Display percentages and confirmed completion positions.

/// An idle chapter is complete only when its final stored sentence has a
/// confirmed completion marker. Do not infer completion from selection alone.
pub fn chapter_complete(total: usize, sentence: usize, confirmed: bool) -> bool {
    confirmed && total > 0 && sentence.checked_add(1) == Some(total)
}

pub fn percent(before: usize, total: usize) -> Option<u32> {
    if total == 0 { return None; }
    let before = before.min(total) as u128;
    let total = total as u128;
    Some(((before * 100 + total / 2) / total) as u32)
}

/// Book progress to one decimal place, as shown in the web timeline.
pub fn percent_tenths(before: usize, total: usize) -> Option<u32> {
    if total == 0 { return None; }
    let before = before.min(total) as u128;
    let total = total as u128;
    Some(((before * 1000 + total / 2) / total) as u32)
}

/// A rounded position must not read as complete while a sentence remains.
/// `before` represents position, not a count of sentences actually heard.
pub fn position_percent(before: usize, total: usize) -> Option<u32> {
    percent(before, total).map(|value| if before < total { value.min(99) } else { value })
}

pub fn position_percent_tenths(before: usize, total: usize) -> Option<u32> {
    percent_tenths(before, total).map(|value| if before < total { value.min(999) } else { value })
}

/// The complement of the displayed position, so both always add up to 100%.
pub fn percent_left(before: usize, total: usize) -> Option<u32> {
    position_percent(before, total).map(|value| 100 - value)
}

/// Narration skips later supplementary chapters, while the displayed book
/// position includes them. Only call the whole book complete at its exact
/// final position, not merely because the spoken cursor has no more work or
/// because a rounded percentage displays 100%.
pub fn completion_message(confirmed: bool, narration_remaining: Option<u64>,
    book_position: Option<(usize, usize)>) -> Option<&'static str> {
    if !confirmed || narration_remaining != Some(0) { return None; }
    match book_position {
        Some((before, total)) if total > 0 && before >= total => Some("Book complete"),
        Some((before, total)) if before < total => Some("Narration complete · later chapters available"),
        _ => Some("Narration complete"),
    }
}

/// The time estimate follows the speech cursor, which can omit supplementary
/// chapters still included in the visible book position.
pub fn remaining_scope_label(book_position: Option<(usize, usize)>,
    narration_remaining: Option<usize>) -> &'static str {
    if book_position.zip(narration_remaining)
        .is_some_and(|((before, total), spoken)| total.saturating_sub(before) > spoken) {
        "Narration left"
    } else {
        "Book left"
    }
}

/// A successful session can finish between UI polls. Only advance when the
/// final segment was fully submitted and its sentence boundary was confirmed.
pub fn finished_position(finished: bool, submitted: u64, boundary_confirmed: bool,
    last: Option<(usize, usize, u64, u64)>) -> Option<(usize, usize)> {
    let (chapter, sentence, start, end) = last?;
    (finished && boundary_confirmed && start < end && end <= submitted).then_some((chapter, sentence))
}

/// On an unpronounceable sentence, advance the selection only when the prior
/// segment was completely submitted and its sentence completion is confirmed.
/// The failed sentence itself remains uncompleted and may be retried or skipped.
pub fn failed_sentence_position(failed: bool, submitted: u64, boundary_confirmed: bool,
    last: Option<(usize, usize, u64, u64)>, failed_sentence: Option<(usize, usize)>) -> Option<(usize, usize)> {
    let (_, _, start, end) = last?;
    (failed && boundary_confirmed && start < end && end <= submitted).then_some(failed_sentence).flatten()
}

/// Keep the outgoing chapter at its confirmed end until the next chapter
/// begins presenting audio, including while playback is paused.
pub fn chapter_end_during_hold(paused: bool, waiting: bool, sentence: usize, total: usize, confirmed: bool) -> bool {
    (paused || waiting) && chapter_complete(total, sentence, confirmed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn percent_left_complements_the_position_and_reaches_zero_only_at_the_end() {
        assert_eq!(percent_left(0, 139), Some(100));
        assert_eq!(percent_left(2, 139), Some(99));
        assert_eq!(percent_left(138, 139), Some(1));
        assert_eq!(percent_left(139, 139), Some(0));
        assert_eq!(percent_left(0, 0), None);
        for before in 0..=48 {
            assert_eq!(percent_left(before, 48).unwrap() + position_percent(before, 48).unwrap(), 100);
        }
    }
    #[test]
    fn failed_sentence_position_requires_a_confirmed_complete_prior_segment() {
        let last = Some((0, 1, 40, 100));
        assert_eq!(failed_sentence_position(true, 100, true, last, Some((0, 2))), Some((0, 2)));
        assert_eq!(failed_sentence_position(true, 100, true, last, Some((2, 0))), Some((2, 0)));
        assert_eq!(failed_sentence_position(false, 100, true, last, Some((0, 2))), None);
        assert_eq!(failed_sentence_position(true, 99, true, last, Some((0, 2))), None);
        assert_eq!(failed_sentence_position(true, 100, false, last, Some((0, 2))), None);
        assert_eq!(failed_sentence_position(true, 100, true, Some((0, 1, 100, 100)), Some((0, 2))), None);
        assert_eq!(failed_sentence_position(true, 100, true, None, Some((0, 2))), None);
        assert_eq!(failed_sentence_position(true, 100, true, last, None), None);
    }
    #[test]
    fn chapter_completion_requires_the_confirmed_final_sentence() {
        assert!(chapter_complete(4, 3, true));
        assert!(!chapter_complete(4, 3, false));
        assert!(!chapter_complete(4, 2, true));
        assert!(!chapter_complete(0, 0, true));
        assert!(!chapter_complete(4, usize::MAX, true));
    }
    #[test]
    fn book_percentage_rounds_to_one_decimal_and_clamps() {
        assert_eq!(percent_tenths(1, 3), Some(333));
        assert_eq!(percent_tenths(2, 3), Some(667));
        assert_eq!(percent_tenths(4, 3), Some(1000));
        assert_eq!(percent_tenths(0, 0), None);
        assert_eq!(percent_tenths(usize::MAX, usize::MAX), Some(1000));
    }
    #[test]
    fn completion_distinguishes_narration_from_book_position() {
        assert_eq!(completion_message(true, Some(0), Some((8, 10))),
            Some("Narration complete · later chapters available"));
        assert_eq!(percent_tenths(9999, 10_000), Some(1000));
        assert_eq!(completion_message(true, Some(0), Some((9999, 10_000))),
            Some("Narration complete · later chapters available"));
        assert_eq!(completion_message(true, Some(0), Some((10, 10))), Some("Book complete"));
        assert_eq!(completion_message(true, Some(0), None), Some("Narration complete"));
        assert_eq!(completion_message(false, Some(0), Some((10, 10))), None);
        assert_eq!(completion_message(true, Some(1), Some((10, 10))), None);
        assert_eq!(completion_message(true, None, Some((10, 10))), None);
    }
    #[test]
    fn remaining_time_labels_the_actual_traversal() {
        assert_eq!(remaining_scope_label(Some((2, 4)), Some(0)), "Narration left");
        assert_eq!(remaining_scope_label(Some((1, 4)), Some(1)), "Narration left");
        assert_eq!(remaining_scope_label(Some((2, 4)), Some(2)), "Book left");
        assert_eq!(remaining_scope_label(None, Some(0)), "Book left");
        assert_eq!(remaining_scope_label(Some((2, 4)), None), "Book left");
    }
    #[test]
    fn chapter_percentage_rounds_like_the_web_and_clamps() {
        assert_eq!(percent(1, 3), Some(33));
        assert_eq!(percent(2, 3), Some(67));
        assert_eq!(percent(1, 8), Some(13));
        assert_eq!(percent(4, 3), Some(100));
        assert_eq!(percent(usize::MAX, usize::MAX), Some(100));
        assert_eq!(percent(0, 0), None);
    }
    #[test]
    fn position_never_rounds_up_to_complete() {
        assert_eq!(position_percent(2, 3), Some(67));
        assert_eq!(position_percent(999, 1000), Some(99));
        assert_eq!(position_percent(1000, 1000), Some(100));
        assert_eq!(position_percent_tenths(9999, 10000), Some(999));
        assert_eq!(position_percent_tenths(10000, 10000), Some(1000));
        assert_eq!(position_percent(0, 0), None);
        assert_eq!(position_percent_tenths(0, 0), None);
    }
    #[test]
    fn final_position_requires_success_and_full_nonempty_submission() {
        let last = Some((2, 8, 100, 200));
        assert_eq!(finished_position(true, 200, true, last), Some((2, 8)));
        assert_eq!(finished_position(true, 200, false, last), None);
        assert_eq!(finished_position(true, 199, true, last), None);
        assert_eq!(finished_position(false, 200, true, last), None);
        assert_eq!(finished_position(true, 200, true, Some((2, 8, 200, 200))), None);
        assert_eq!(finished_position(true, 200, true, None), None);
    }
    #[test]
    fn chapter_end_hold_requires_current_confirmed_last_sentence() {
        assert!(chapter_end_during_hold(true, false, 2, 3, true));
        assert!(chapter_end_during_hold(false, true, 2, 3, true));
        assert!(!chapter_end_during_hold(false, false, 2, 3, true));
        assert!(!chapter_end_during_hold(true, true, 2, 3, false));
        assert!(!chapter_end_during_hold(true, true, 1, 3, true));
        assert!(!chapter_end_during_hold(true, true, 0, 0, true));
        assert!(!chapter_end_during_hold(true, true, usize::MAX, 3, true));
    }
}
