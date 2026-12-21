//! Pure decision for the optional reader-only touch guard.
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TouchSnapshot<I, G> {
    pub id: I,
    pub index: usize,
    pub geometry: G,
}

pub(super) fn same_target<I: PartialEq, G: PartialEq>(
    snapshot: Option<TouchSnapshot<I, G>>,
    id: I,
    index: usize,
    geometry: G,
    ranges: &[Range<usize>],
) -> bool {
    snapshot.is_some_and(|s| {
        s.id == id && s.geometry == geometry && ranges.iter().any(|r| r.contains(&s.index) && r.contains(&index))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot() -> Option<TouchSnapshot<u64, (i32, i32)>> {
        Some(TouchSnapshot { id: 42, index: 4, geometry: (10, 20) })
    }
    #[test]
    fn permits_same_sentence_after_highlight_only_redraw() {
        assert!(same_target(snapshot(), 42, 6, (10, 20), &[0..10, 11..20]));
    }
    #[test]
    fn rejects_new_sentence_scroll_or_viewport_change() {
        let ranges = &[0..10, 11..20];
        assert!(!same_target(snapshot(), 42, 11, (10, 20), ranges));
        assert!(!same_target(snapshot(), 42, 6, (9, 20), ranges));
        assert!(!same_target(snapshot(), 42, 6, (10, 19), ranges));
    }
    #[test]
    fn rejects_missing_state_and_other_pointers() {
        assert!(!same_target(None::<TouchSnapshot<u64, (i32, i32)>>, 42, 6, (10, 20), &[0..10]));
        assert!(!same_target(snapshot(), 43, 6, (10, 20), &[0..10]));
        assert!(!same_target(snapshot(), 42, 10, (10, 20), &[0..10]));
    }
}
