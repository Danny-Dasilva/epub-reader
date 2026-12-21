//! One-shot, measured sentence navigation. No proportional position guesses.

/// Opening a chapter at its beginning preserves leading images. Explicitly
/// selecting a sentence instead reveals that sentence, including index zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealIntent {
    OpenChapter,
    Explicit,
}

pub fn should_reveal(index: usize, intent: RevealIntent) -> bool {
    index != 0 || intent == RevealIntent::Explicit
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub revision: u64,
    pub chapter: usize,
    pub sentence: usize,
    pub offset: usize,
}

#[derive(Default)]
pub struct SentenceReveal {
    revision: u64,
    pending: Option<Request>,
}

impl SentenceReveal {
    pub fn request(&mut self, chapter: usize, sentence: usize, offset: usize) {
        self.revision = self.revision.wrapping_add(1);
        self.pending = Some(Request { revision: self.revision, chapter, sentence, offset });
    }

    pub fn cancel(&mut self) -> bool {
        self.pending.take().is_some()
    }

    pub fn pending(&self) -> Option<Request> { self.pending }

    /// A later navigation, book change, user scroll or layout change must
    /// prevent a queued paint callback from overriding the user's position.
    pub fn complete_if_current(&mut self, request: Request, same_book: bool,
        chapter: usize, sentence: usize, unchanged_view: bool) -> bool {
        if self.pending != Some(request) || !same_book || !unchanged_view
            || chapter != request.chapter || sentence != request.sentence {
            return false;
        }
        self.pending = None;
        true
    }
}

/// Convert an original chapter byte offset to a byte boundary in this row.
pub fn local_offset(request: Request, row_start: usize, text: &str) -> Option<usize> {
    let index = request.offset.checked_sub(row_start)?;
    (index < text.len() && text.is_char_boundary(index)).then_some(index)
}

/// Last character of the sentence beginning at the measured row offset.
/// A hidden duplicate heading may redirect the request to the next sentence,
/// so select by the actual offset rather than the saved sentence index.
pub fn sentence_end_offset(start: usize, text: &str, ranges: &[(std::ops::Range<usize>, usize)]) -> Option<usize> {
    let range = ranges.iter().find(|(range, _)| range.start == start)?.0.clone();
    if range.end > text.len() || range.start >= range.end || !text.is_char_boundary(range.end) { return None; }
    text.get(range.start..range.end)?.char_indices().next_back().map(|(index, _)| range.start + index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_navigation_or_user_scroll_invalidates_old_callbacks() {
        let mut state = SentenceReveal::default();
        state.request(1, 12, 85);
        let old = state.pending().unwrap();
        state.request(1, 13, 100);
        let next = state.pending().unwrap();
        assert!(!state.complete_if_current(old, true, 1, 12, true));
        assert_eq!(state.pending(), Some(next));
        assert!(state.cancel());
        assert!(!state.complete_if_current(next, true, 1, 13, true));
        assert!(!state.cancel());
    }

    #[test]
    fn only_the_same_book_sentence_and_unmoved_view_can_consume_a_request() {
        let mut state = SentenceReveal::default();
        state.request(2, 4, 18);
        let request = state.pending().unwrap();
        assert!(!state.complete_if_current(request, false, 2, 4, true));
        assert!(!state.complete_if_current(request, true, 1, 4, true));
        assert!(!state.complete_if_current(request, true, 2, 5, true));
        assert!(!state.complete_if_current(request, true, 2, 4, false));
        assert!(state.complete_if_current(request, true, 2, 4, true));
        assert!(!state.complete_if_current(request, true, 2, 4, true));
    }

    #[test]
    fn local_offsets_are_bounded_utf8_byte_positions() {
        let mut state = SentenceReveal::default();
        state.request(0, 1, 11);
        let mut request = state.pending().unwrap();
        assert_eq!(local_offset(request, 10, "éclair"), None); // inside é
        request.offset = 12;
        assert_eq!(local_offset(request, 10, "éclair"), Some(2));
        request.offset = 9;
        assert_eq!(local_offset(request, 10, "éclair"), None);
        request.offset = 10 + "éclair".len();
        assert_eq!(local_offset(request, 10, "éclair"), None);
    }

    #[test]
    fn sentence_end_uses_utf8_character_boundaries_and_actual_target() {
        let text = "First. 🐈 second.";
        let ranges = vec![(0..6, 0), (7..text.len(), 1)];
        assert_eq!(sentence_end_offset(7, text, &ranges), Some(text.len() - 1));
        assert_eq!(sentence_end_offset(0, text, &ranges), Some(5));
        assert_eq!(sentence_end_offset(8, text, &ranges), None);
        assert_eq!(sentence_end_offset(7, text, &[(7..8, 1)]), None);
        assert_eq!(sentence_end_offset(7, text, &[(7..11, 1)]), Some(7));
    }
}
