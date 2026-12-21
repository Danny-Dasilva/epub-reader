//! Spoken-text paint is limited to the currently presented sentence.
use std::ops::Range;

#[derive(Default)]
pub struct SpokenProgress {
    identity: Option<(usize, usize)>,
    range: Option<Range<usize>>,
    frame: u64,
}
impl SpokenProgress {
    pub fn clear(&mut self) { *self = Self::default(); }
    pub fn range(&self) -> Option<Range<usize>> { self.range.clone() }

    /// The active word starts at a presented frame. During a timing gap, a
    /// previously observed word may be faded only after its end has passed.
    pub fn observe(&mut self, identity: Option<(usize, usize)>, sentence: Option<Range<usize>>,
        frame: u64, active: Option<(&Range<usize>, u64)>, previous: Option<(&Range<usize>, u64)>) -> bool {
        let old = self.range.clone();
        let Some(identity) = identity else {
            self.clear(); return old.is_some();
        };
        let Some(sentence) = sentence.filter(|range| range.start < range.end) else {
            self.clear(); return old.is_some();
        };
        let same = self.identity == Some(identity) && frame >= self.frame;
        if !same { self.range = None; }
        self.identity = Some(identity);
        self.frame = frame;
        let valid = |range: &Range<usize>| range.start >= sentence.start && range.end <= sentence.end && range.start < range.end;
        if frame != 0 {
            let end = if let Some((range, _)) = active.filter(|(range, _)| valid(range)) {
                Some(range.start)
            } else if same {
                previous.filter(|(range, end_frame)| valid(range) && frame >= *end_frame).map(|(range, _)| range.end)
            } else { None };
            if let Some(end) = end { self.range = (sentence.start < end).then_some(sentence.start..end); }
        }
        old != self.range
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fades_only_confirmed_words_and_holds_through_a_timing_gap() {
        let mut p = SpokenProgress::default();
        let a = 10..13; let b = 14..18;
        assert!(!p.observe(Some((0, 0)), Some(10..25), 1, Some((&a, 5)), None));
        assert_eq!(p.range(), None);
        assert!(p.observe(Some((0, 0)), Some(10..25), 5, None, Some((&a, 5))));
        assert_eq!(p.range(), Some(10..13));
        assert!(!p.observe(Some((0, 0)), Some(10..25), 6, None, None));
        assert!(p.observe(Some((0, 0)), Some(10..25), 8, Some((&b, 12)), None));
        assert_eq!(p.range(), Some(10..14));
    }
    #[test]
    fn sentence_changes_clock_regressions_and_foreign_ranges_do_not_leak() {
        let mut p = SpokenProgress::default();
        let a = 10..13; let b = 14..18; let foreign = 30..35;
        p.observe(Some((0, 0)), Some(10..25), 8, Some((&b, 12)), None);
        assert!(p.observe(Some((0, 1)), Some(30..40), 9, None, Some((&b, 12))));
        assert_eq!(p.range(), None);
        p.observe(Some((0, 1)), Some(30..40), 10, Some((&foreign, 15)), None);
        assert_eq!(p.range(), None);
        p.observe(Some((0, 0)), Some(10..25), 20, Some((&b, 22)), None);
        assert!(p.observe(Some((0, 0)), Some(10..25), 2, Some((&a, 5)), None));
        assert_eq!(p.range(), None);
        p.clear(); assert_eq!(p.range(), None);
    }

    #[test]
    fn an_unmapped_output_interval_clears_previously_spoken_text() {
        let mut p = SpokenProgress::default();
        let word = 14..18;
        assert!(p.observe(Some((0, 0)), Some(10..25), 8, Some((&word, 12)), None));
        assert_eq!(p.range(), Some(10..14));
        assert!(p.observe(None, None, 20, None, None));
        assert_eq!(p.range(), None);
        assert!(!p.observe(None, None, 21, None, None));
        // Re-entering the same sentence after a gap must not restore old text.
        assert!(!p.observe(Some((0, 0)), Some(10..25), 22, None, None));
        assert_eq!(p.range(), None);
    }
}
