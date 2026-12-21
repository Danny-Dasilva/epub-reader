//! Select a neighbouring sentence without changing a book's persisted indices.

/// Explicitly selected supplementary chapters remain traversable within the
/// current chapter; crossing a chapter boundary follows the linear spine.
pub fn candidate_chapter(current: usize, candidate: usize, linear: bool) -> bool {
    current == candidate || linear
}

#[cfg(test)]
pub fn adjacent(
    lengths: &[usize],
    chapter: usize,
    sentence: usize,
    forward: bool,
) -> Option<(usize, usize)> {
    let length = *lengths.get(chapter)?;
    if forward {
        if let Some(next) = sentence.checked_add(1).filter(|next| *next < length) {
            return Some((chapter, next));
        }
        lengths
            .iter()
            .enumerate()
            .skip(chapter + 1)
            .find_map(|(index, length)| (*length > 0).then_some((index, 0)))
    } else {
        if length > 0 && sentence > 0 {
            return Some((chapter, sentence.min(length) - 1));
        }
        lengths[..chapter]
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, length)| length.checked_sub(1).map(|last| (index, last)))
    }
}

/// Skip stored entries that the narration cursor does not speak (for example,
/// a synthetic title which exactly duplicates the first real heading).
#[cfg(test)]
pub fn adjacent_spoken(
    lengths: &[usize],
    chapter: usize,
    sentence: usize,
    forward: bool,
    eligible_chapter: impl FnMut(usize) -> bool,
    spoken: impl FnMut(usize, usize) -> bool,
) -> Option<(usize, usize)> {
    adjacent_spoken_by(lengths.len(), |chapter| lengths[chapter], chapter, sentence,
        forward, eligible_chapter, spoken)
}

/// Fetch chapter lengths only as traversal needs them. In particular, a move
/// inside one chapter does not allocate or scan an entire book's spine.
pub fn adjacent_spoken_by(
    chapter_count: usize,
    mut length: impl FnMut(usize) -> usize,
    mut chapter: usize,
    mut sentence: usize,
    forward: bool,
    mut eligible_chapter: impl FnMut(usize) -> bool,
    mut spoken: impl FnMut(usize, usize) -> bool,
) -> Option<(usize, usize)> {
    if chapter >= chapter_count { return None; }
    loop {
        let current_length = length(chapter);
        let next = if forward {
            sentence.checked_add(1).filter(|next| *next < current_length)
                .map(|next| (chapter, next))
                .or_else(|| ((chapter + 1)..chapter_count).find_map(|index| (length(index) > 0).then_some((index, 0))))
        } else if current_length > 0 && sentence > 0 {
            Some((chapter, sentence.min(current_length) - 1))
        } else {
            (0..chapter).rev().find_map(|index| length(index).checked_sub(1).map(|last| (index, last)))
        };
        let (next_chapter, next_sentence) = next?;
        // A supplementary chapter cannot contribute any target when crossing
        // into it. Skip its whole stored range, even for very large chapters.
        if !eligible_chapter(next_chapter) {
            chapter = next_chapter;
            sentence = if forward { length(next_chapter).saturating_sub(1) } else { 0 };
            continue;
        }
        if spoken(next_chapter, next_sentence) {
            return Some((next_chapter, next_sentence));
        }
        chapter = next_chapter;
        sentence = next_sentence;
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SelectionAction {
    /// Restart immediately from the selected sentence in a new audio epoch.
    Restart,
    /// The reader is stopped or paused; select without starting playback.
    Select,
}

pub fn selection_action(playing: bool, paused: bool) -> SelectionAction {
    if playing && !paused {
        SelectionAction::Restart
    } else {
        SelectionAction::Select
    }
}

/// Explicit web-style seeking starts the chosen sentence even when playback
/// was paused or stopped. Other navigation can retain the existing state.
pub fn seek_action(playing: bool, paused: bool, play_selection: bool) -> SelectionAction {
    if play_selection { SelectionAction::Restart } else { selection_action(playing, paused) }
}

#[cfg(test)]
mod tests {
    use super::{SelectionAction, adjacent, adjacent_spoken, adjacent_spoken_by, candidate_chapter, selection_action, seek_action};

    #[test]
    fn within_chapter_navigation_reads_only_the_current_chapter() {
        let mut reads = Vec::new();
        let result = adjacent_spoken_by(1_000_000, |chapter| { reads.push(chapter); 10 },
            500_000, 4, true, |_| true, |_, _| true);
        assert_eq!(result, Some((500_000, 5)));
        assert_eq!(reads, [500_000]);
        let mut reads = Vec::new();
        let result = adjacent_spoken_by(1_000_000, |chapter| { reads.push(chapter); 10 },
            500_000, 4, false, |_| true, |_, _| true);
        assert_eq!(result, Some((500_000, 3)));
        assert_eq!(reads, [500_000]);
        assert_eq!(adjacent_spoken_by(0, |_| panic!("invalid chapter lookup"), 0, 0, true,
            |_| true, |_, _| true), None);
    }

    #[test]
    fn lazy_navigation_matches_reference_for_empty_and_stale_positions() {
        let lengths = [2, 0, 1];
        for chapter in 0..=3 {
            for sentence in [0, 1, usize::MAX] {
                for forward in [false, true] {
                    let expected = adjacent(&lengths, chapter, sentence, forward);
                    let actual = adjacent_spoken_by(lengths.len(), |index| lengths[index], chapter,
                        sentence, forward, |_| true, |_, _| true);
                    assert_eq!(actual, expected, "chapter={chapter}, sentence={sentence}, forward={forward}");
                }
            }
        }
    }

    #[test]
    fn skips_supplementary_chapters_across_boundaries_in_both_directions() {
        let lengths = [2, 2, 2];
        let linear = [true, false, true];
        let adjacent_from = |chapter, sentence, forward| adjacent_spoken(&lengths, chapter, sentence, forward,
            |candidate| candidate_chapter(chapter, candidate, linear[candidate]), |_, _| true);
        assert_eq!(adjacent_from(0, 1, true), Some((2, 0)));
        assert_eq!(adjacent_from(2, 0, false), Some((0, 1)));
        assert_eq!(adjacent_from(1, 0, true), Some((1, 1)));
        assert_eq!(adjacent_from(1, 1, true), Some((2, 0)));
        assert_eq!(adjacent_from(1, 0, false), Some((0, 1)));
    }

    #[test]
    fn crossing_a_large_supplementary_chapter_does_not_scan_its_sentences() {
        let lengths = [2, 1_000_000, 2];
        for (chapter, sentence, forward, expected) in [(0, 1, true, (2, 0)), (2, 0, false, (0, 1))] {
            let mut examined = 0;
            let target = adjacent_spoken(&lengths, chapter, sentence, forward, |candidate| candidate != 1,
                |_, _| { examined += 1; true });
            assert_eq!(target, Some(expected));
            assert_eq!(examined, 1);
        }
    }

    #[test]
    fn chapter_skipping_matches_per_sentence_navigation() {
        let lengths = [2, 3, 0, 2];
        for linear_bits in 0u8..16 {
            for hidden_bits in 0u8..16 {
                for original in [0, 1, 3] {
                    for sentence in 0..lengths[original] {
                        for forward in [false, true] {
                            let eligible = |candidate: usize| candidate == original || linear_bits & (1 << candidate) != 0;
                            let spoken = |candidate: usize, index: usize| index != 0 || hidden_bits & (1 << candidate) == 0;
                            let mut cursor = (original, sentence);
                            let reference = loop {
                                let Some(next) = adjacent(&lengths, cursor.0, cursor.1, forward) else { break None };
                                if eligible(next.0) && spoken(next.0, next.1) { break Some(next) }
                                cursor = next;
                            };
                            assert_eq!(adjacent_spoken(&lengths, original, sentence, forward, eligible, spoken), reference);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn moves_within_and_across_empty_chapters() {
        let lengths = [3, 0, 2];
        assert_eq!(adjacent(&lengths, 0, 0, true), Some((0, 1)));
        assert_eq!(adjacent(&lengths, 0, 2, true), Some((2, 0)));
        assert_eq!(adjacent(&lengths, 2, 0, false), Some((0, 2)));
        assert_eq!(adjacent(&lengths, 2, 1, false), Some((2, 0)));
    }

    #[test]
    fn boundaries_invalid_indices_and_empty_book_do_not_wrap() {
        let lengths = [2, 0, 1];
        assert_eq!(adjacent(&lengths, 0, 0, false), None);
        assert_eq!(adjacent(&lengths, 2, 0, true), None);
        assert_eq!(adjacent(&lengths, 0, usize::MAX, true), Some((2, 0)));
        assert_eq!(adjacent(&lengths, 0, usize::MAX, false), Some((0, 1)));
        assert_eq!(adjacent(&lengths, 1, 0, false), Some((0, 1)));
        assert_eq!(adjacent(&lengths, 3, 0, true), None);
        assert_eq!(adjacent(&[], 0, 0, false), None);
    }

    #[test]
    fn skips_unspoken_synthetic_title_in_both_directions() {
        let spoken = |chapter, sentence| !(chapter == 1 && sentence == 0);
        assert_eq!(adjacent_spoken(&[2, 3], 0, 1, true, |_| true, spoken), Some((1, 1)));
        assert_eq!(adjacent_spoken(&[2, 3], 1, 1, false, |_| true, spoken), Some((0, 1)));
        assert_eq!(adjacent_spoken(&[1], 0, 0, true, |_| true, |_, _| false), None);
    }

    #[test]
    fn playing_restarts_paused_does_not_and_sleep_timer_is_preserved() {
        assert_eq!(selection_action(true, false), SelectionAction::Restart);
        assert_eq!(selection_action(true, true), SelectionAction::Select);
        assert_eq!(selection_action(false, false), SelectionAction::Select);
    }

    #[test]
    fn explicit_seek_plays_from_every_prior_state() {
        for (playing, paused) in [(false, false), (true, true), (true, false)] {
            assert_eq!(seek_action(playing, paused, true), SelectionAction::Restart);
            assert_eq!(seek_action(playing, paused, false), selection_action(playing, paused));
        }
    }
}
