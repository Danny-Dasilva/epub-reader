//! Distinguish an unexpected worker exit from an intentional cancellation.
use std::sync::atomic::{AtomicBool, Ordering};

pub fn finish(alive: &AtomicBool, unexpected: &AtomicBool, done: &AtomicBool) {
    if alive.swap(false, Ordering::AcqRel) {
        unexpected.store(true, Ordering::Relaxed);
    }
    // Publish the exit reason before observers see completion.
    done.store(true, Ordering::Release);
}

pub fn unexpected(done: &AtomicBool, unexpected: &AtomicBool) -> bool {
    done.load(Ordering::Acquire) && unexpected.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_only_a_worker_that_exits_while_still_requested() {
        let alive = AtomicBool::new(true);
        let error = AtomicBool::new(false);
        let done = AtomicBool::new(false);
        assert!(!unexpected(&done, &error));
        finish(&alive, &error, &done);
        assert!(unexpected(&done, &error));
        assert!(!alive.load(Ordering::Relaxed));

        let cancelled = AtomicBool::new(false);
        let error = AtomicBool::new(false);
        let done = AtomicBool::new(false);
        finish(&cancelled, &error, &done);
        assert!(!unexpected(&done, &error));
        assert!(done.load(Ordering::Relaxed));
    }
}
