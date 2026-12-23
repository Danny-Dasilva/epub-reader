//! Notification navigation requests are tied to their originating playback epoch.
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command { Previous, Next, Back, Forward }
impl Command {
    pub fn from_code(code: i32) -> Option<Self> {
        match code { 1 => Some(Self::Previous), 2 => Some(Self::Next), 3 => Some(Self::Back), 4 => Some(Self::Forward), _ => None }
    }
}
pub fn is_current(origin: &Arc<AtomicBool>, current: &Arc<AtomicBool>) -> bool {
    Arc::ptr_eq(origin, current) && current.load(Ordering::Acquire)
}
/// Accept older jobs only along an uninterrupted chain of media seeks.
#[derive(Default)]
pub struct Lineage {
    current: Option<Arc<AtomicBool>>,
    ancestors: std::collections::VecDeque<Arc<AtomicBool>>,
}
impl Lineage {
    pub fn accepts(&self, origin: &Arc<AtomicBool>, current: &Arc<AtomicBool>, generation: u64, latest: u64) -> bool {
        if generation != latest { return false; }
        if is_current(origin, current) { return true; }
        current.load(Ordering::Acquire)
            && self.current.as_ref().is_some_and(|expected| Arc::ptr_eq(expected, current))
            && self.ancestors.iter().any(|older| Arc::ptr_eq(older, origin))
    }
    pub fn advance(&mut self, before: Arc<AtomicBool>, after: &Arc<AtomicBool>) {
        if Arc::ptr_eq(&before, after) { return; }
        if !after.load(Ordering::Acquire) { self.clear(); return; }
        if !self.current.as_ref().is_some_and(|current| Arc::ptr_eq(current, &before)) {
            self.ancestors.clear();
        }
        if self.ancestors.len() == 16 { self.ancestors.pop_front(); }
        self.ancestors.push_back(before);
        self.current = Some(after.clone());
    }
    fn clear(&mut self) { self.current = None; self.ancestors.clear(); }
}

/// Apply an ordered burst to a virtual position before starting one replacement job.
#[derive(Debug, PartialEq, Eq)]
pub struct Selection { pub chapter: usize, pub sentence: usize, pub force_play: bool }
pub fn resolve(
    mut chapter: usize, mut sentence: usize, commands: &[Command], stop_at_chapter_boundary: bool,
    mut adjacent: impl FnMut(usize, usize, bool) -> Option<(usize, usize)>,
    mut skip: impl FnMut(usize, usize, bool) -> Option<usize>,
) -> Option<Selection> {
    let mut touched = false;
    let mut force_play = false;
    for command in commands {
        match command {
            Command::Previous | Command::Next => {
                if let Some((next_chapter, next_sentence)) = adjacent(chapter, sentence, *command == Command::Next) {
                    let crossed = chapter != next_chapter;
                    chapter = next_chapter; sentence = next_sentence; touched = true;
                    if crossed && stop_at_chapter_boundary { break; }
                }
            }
            Command::Back | Command::Forward => {
                if let Some(target) = skip(chapter, sentence, *command == Command::Forward) {
                    sentence = target;
                    touched = true;
                    force_play = true;
                }
            }
        }
    }
    touched.then_some(Selection { chapter, sentence, force_play })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chapter_seek::{approximate_skip_in_span, TimelineSpan};
    #[test]
    fn ordered_burst_keeps_each_navigation_and_clamps_at_boundaries() {
        let adjacent = |chapter, sentence, forward| {
            if forward { if sentence < 9 { Some((chapter, sentence + 1)) } else { Some((chapter + 1, 0)) } }
            else if sentence > 0 { Some((chapter, sentence - 1)) } else { None }
        };
        let skip = |_, sentence, forward| approximate_skip_in_span(sentence, &TimelineSpan::new(10, 0), forward);
        assert_eq!(resolve(0, 3, &[Command::Next, Command::Next, Command::Back, Command::Forward], false, adjacent, skip),
            Some(Selection { chapter: 0, sentence: 5, force_play: true }));
        assert_eq!(resolve(0, 8, &[Command::Next, Command::Next, Command::Next], false, adjacent, skip),
            Some(Selection { chapter: 1, sentence: 1, force_play: false }));
        assert_eq!(resolve(0, 9, &[Command::Next, Command::Previous], true, adjacent, skip),
            Some(Selection { chapter: 1, sentence: 0, force_play: false }));
        assert_eq!(resolve(0, 0, &[Command::Previous], false, adjacent, skip), None);
        assert_eq!(resolve(0, 0, &[Command::Back], false, adjacent, skip),
            Some(Selection { chapter: 0, sentence: 0, force_play: true }));
        let skip_hidden = |_, sentence, forward| approximate_skip_in_span(sentence, &TimelineSpan::new(10, 1), forward);
        assert_eq!(resolve(0, 0, &[Command::Forward], false, adjacent, skip_hidden),
            Some(Selection { chapter: 0, sentence: 5, force_play: true }));
    }
    #[test]
    fn media_handoffs_preserve_earlier_commands_but_not_unrelated_seeks() {
        let old = Arc::new(AtomicBool::new(true));
        let next = Arc::new(AtomicBool::new(true));
        let third = Arc::new(AtomicBool::new(true));
        let unrelated = Arc::new(AtomicBool::new(true));
        let mut chain = Lineage::default();
        old.store(false, Ordering::Release);
        chain.advance(old.clone(), &next);
        assert!(chain.accepts(&old, &next, 2, 2));
        next.store(false, Ordering::Release);
        chain.advance(next.clone(), &third);
        assert!(chain.accepts(&old, &third, 2, 2));
        assert!(chain.accepts(&next, &third, 2, 2));
        assert!(!chain.accepts(&old, &unrelated, 2, 2));
        // An explicit later play/pause command supersedes an older queued seek.
        assert!(!chain.accepts(&old, &third, 2, 3));
        third.store(false, Ordering::Release);
        assert!(!chain.accepts(&old, &third, 2, 2));
    }
    #[test]
    fn stale_and_cancelled_jobs_cannot_navigate_replacements() {
        let old = Arc::new(AtomicBool::new(true));
        let new = Arc::new(AtomicBool::new(true));
        assert!(is_current(&old, &old));
        assert!(!is_current(&old, &new));
        old.store(false, Ordering::Release);
        assert!(!is_current(&old, &old));
        assert_eq!(Command::from_code(5), None);
    }
}
