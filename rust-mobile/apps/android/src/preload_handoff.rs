//! Observe a single in-flight sentence without transferring cache ownership.
use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};
use std::time::{Duration, Instant};

/// Only wait for later work when every earlier spoken sentence is retained.
/// Bound UI-thread inspection even for very long chapters.
pub fn retained_prefix(first: usize, preparing: usize, mut contains: impl FnMut(usize) -> bool) -> bool {
    let Some(count) = preparing.checked_sub(first) else { return false; };
    (1..=16).contains(&count) && (first..preparing).all(&mut contains)
}

pub struct Wait { deadline: Instant }
impl Wait {
    pub fn new(now: Instant) -> Self { Self { deadline: now + Duration::from_millis(600) } }
    /// Give in-flight synthesis a chance to enter the bounded cache instead
    /// of discarding its work and synthesizing the same sentence again.
    /// Leokani inference can be interrupted; the best choice depends on how
    /// much work remains and whether foreground playback can stream chunks.
    pub fn synthesis(now: Instant) -> Self { Self { deadline: now + Duration::from_secs(120) } }
    pub fn should_wait(&self, pending: bool, aligning: bool, now: Instant) -> bool {
        pending && aligning && now < self.deadline
    }
}

#[derive(Default)]
pub struct AlignmentPhase(AtomicUsize);

pub struct Guard(Arc<AlignmentPhase>);

impl AlignmentPhase {
    pub fn begin(self: &Arc<Self>, sentence: usize) -> Option<Guard> {
        let encoded = sentence.checked_add(1)?;
        self.0.store(encoded, Ordering::Release);
        Some(Guard(self.clone()))
    }

    pub fn is_aligning(&self, sentence: usize) -> bool {
        sentence.checked_add(1).is_some_and(|encoded| self.0.load(Ordering::Acquire) == encoded)
    }
}

impl Drop for Guard {
    fn drop(&mut self) { self.0.0.store(0, Ordering::Release); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retained_prefix_requires_every_intervening_sentence_and_is_bounded() {
        let ready = [3, 4, 6];
        assert!(retained_prefix(3, 5, |index| ready.contains(&index)));
        assert!(!retained_prefix(3, 7, |index| ready.contains(&index)));
        assert!(!retained_prefix(3, 3, |_| true));
        assert!(!retained_prefix(3, 2, |_| true));
        assert!(retained_prefix(3, 19, |_| true));
        assert!(!retained_prefix(3, 20, |_| true));
        assert!(!retained_prefix(usize::MAX, 0, |_| true));
    }
    #[test]
    fn wait_is_bounded_and_ends_for_completion_or_cancellation() {
        let start = Instant::now();
        let wait = Wait::new(start);
        assert!(wait.should_wait(true, true, start));
        assert!(wait.should_wait(true, true, start + Duration::from_millis(599)));
        assert!(!wait.should_wait(true, true, start + Duration::from_millis(600)));
        assert!(!wait.should_wait(false, true, start));
        assert!(!wait.should_wait(true, false, start));
        let synthesis = Wait::synthesis(start);
        assert!(synthesis.should_wait(true, true, start + Duration::from_secs(119)));
        assert!(!synthesis.should_wait(true, true, start + Duration::from_secs(120)));
        assert!(!synthesis.should_wait(false, true, start));
        assert!(!synthesis.should_wait(true, false, start));
    }
    #[test]
    fn identifies_only_the_current_sentence_and_clears_on_every_exit() {
        let phase = Arc::new(AlignmentPhase::default());
        assert!(!phase.is_aligning(0));
        {
            let _guard = phase.begin(0).unwrap();
            assert!(phase.is_aligning(0));
            assert!(!phase.is_aligning(1));
        }
        assert!(!phase.is_aligning(0));
        assert!(phase.begin(usize::MAX).is_none());
    }
    #[test]
    fn clears_after_unwind() {
        let phase = Arc::new(AlignmentPhase::default());
        let clone = phase.clone();
        let _ = std::thread::spawn(move || { let _guard = clone.begin(9).unwrap(); panic!("synthetic"); }).join();
        assert!(!phase.is_aligning(9));
    }
}
