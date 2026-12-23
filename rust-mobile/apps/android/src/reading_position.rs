//! The reading position after scrolling without audio.
use std::ops::Range;

/// A laid-out text row: window coordinates, and each sentence's byte range.
pub struct Row<'a> {
    pub top: f32,
    pub height: f32,
    pub sentences: &'a [(Range<usize>, usize)],
}

/// The sentence to continue from, or `None` while the current one is still
/// on screen. Heights within a row are estimated from text length, which is
/// close enough to choose a sentence; revealing it later measures exactly.
pub fn after_scroll(rows: &[Row], current: usize, viewport_top: f32, viewport_bottom: f32) -> Option<usize> {
    if !viewport_top.is_finite() || !viewport_bottom.is_finite() || viewport_bottom <= viewport_top { return None; }
    let mut covering = None;
    let mut first = None;
    for row in rows {
        let length = row.sentences.last().map_or(0, |(range, _)| range.end);
        if length == 0 || !row.top.is_finite() || !row.height.is_finite() || row.height <= 0. { continue; }
        let at = |offset: usize| row.top + row.height * offset as f32 / length as f32;
        for (range, sentence) in row.sentences {
            let (top, bottom) = (at(range.start), at(range.end));
            if bottom <= viewport_top + 1. || top >= viewport_bottom - 1. { continue; }
            if *sentence == current { return None; }
            if top >= viewport_top - 1. { first.get_or_insert(*sentence); } else { covering = Some(*sentence); }
        }
    }
    first.or(covering)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visible_position_stays_and_a_scrolled_one_moves_to_the_first_whole_sentence() {
        let one = [(0..50, 0), (50..100, 1)];
        let two = [(0..100, 2)];
        let rows = |shift: f32| [Row { top: 100. - shift, height: 200., sentences: &one },
            Row { top: 300. - shift, height: 100., sentences: &two }];
        assert_eq!(after_scroll(&rows(0.), 0, 100., 500.), None);
        assert_eq!(after_scroll(&rows(50.), 0, 100., 500.), None);
        assert_eq!(after_scroll(&rows(100.), 0, 100., 500.), Some(1));
        assert_eq!(after_scroll(&rows(150.), 0, 100., 500.), Some(2));
        // Scrolling back up moves the position back as well.
        assert_eq!(after_scroll(&rows(0.), 9, 100., 500.), Some(0));
    }

    #[test]
    fn one_sentence_taller_than_the_screen_and_empty_layouts() {
        let long = [(0..900, 4)];
        assert_eq!(after_scroll(&[Row { top: -500., height: 2000., sentences: &long }], 0, 100., 500.), Some(4));
        assert_eq!(after_scroll(&[], 0, 100., 500.), None);
        assert_eq!(after_scroll(&[Row { top: 0., height: 0., sentences: &long }], 0, 100., 500.), None);
        assert_eq!(after_scroll(&[Row { top: 0., height: 10., sentences: &long }], 0, 0., 0.), None);
    }
}
