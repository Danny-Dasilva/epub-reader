//! Latest-only queue for a single background image preparation worker.
//!
//! The caller serializes access with a mutex. At most one current job and one
//! replacement are held; submitting another chapter replaces the pending job.

pub struct LatestWork<T> {
    pending: Option<T>,
    running: bool,
}

/// A decoded image belongs only to the same row plan, chapter and book.
pub fn is_current(generation: u64, expected_generation: u64,
    chapter: usize, expected_chapter: usize, same_book: bool) -> bool {
    generation == expected_generation && chapter == expected_chapter && same_book
}

/// Hand off the first image promptly, then limit later batches to four items.
#[cfg(feature = "benchmark-background-image-batches")]
pub fn batch_len(completed: usize, remaining: usize) -> usize {
    remaining.min(if completed == 0 { 1 } else { 4 })
}

impl<T> Default for LatestWork<T> {
    fn default() -> Self { Self { pending: None, running: false } }
}

impl<T> LatestWork<T> {
    /// Returns true only when the caller must start the sole worker.
    pub fn submit(&mut self, job: T) -> bool {
        self.pending = Some(job);
        if self.running { false } else { self.running = true; true }
    }

    /// Take the newest pending job, or atomically mark the worker idle.
    pub fn next(&mut self) -> Option<T> {
        match self.pending.take() {
            Some(job) => Some(job),
            None => { self.running = false; None }
        }
    }

    /// The active job should stop after its current non-preemptible decode.
    pub fn superseded(&self) -> bool { self.pending.is_some() }

    pub fn stop(&mut self) { self.pending = None; self.running = false; }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "benchmark-background-image-batches")]
    #[test]
    fn batch_plan_prioritizes_first_image_and_bounds_following_batches() {
        assert_eq!(batch_len(0, 0), 0);
        assert_eq!(batch_len(0, 100), 1);
        assert_eq!(batch_len(1, 100), 4);
        assert_eq!(batch_len(5, 2), 2);
    }
    #[test]
    fn rapid_navigation_keeps_only_the_latest_pending_job() {
        let mut queue = LatestWork::default();
        assert!(queue.submit(1));
        assert_eq!(queue.next(), Some(1));
        assert!(!queue.submit(2));
        assert!(!queue.submit(3));
        assert!(queue.superseded());
        assert_eq!(queue.next(), Some(3));
        assert_eq!(queue.next(), None);
        assert!(queue.submit(4));
        queue.stop();
        assert!(queue.submit(5));
    }
    #[test]
    fn late_results_cannot_replace_another_book_chapter_or_row_plan() {
        assert!(is_current(3, 3, 4, 4, true));
        assert!(!is_current(4, 3, 4, 4, true));
        assert!(!is_current(3, 3, 5, 4, true));
        assert!(!is_current(3, 3, 4, 4, false));
    }
    #[test]
    fn concurrent_rapid_navigation_replaces_pending_work_without_spawning_workers() {
        use std::sync::{Arc, Mutex, mpsc};
        let queue = Arc::new(Mutex::new(LatestWork::default()));
        assert!(queue.lock().unwrap().submit(0));
        let (ready_tx, ready_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let worker_queue = queue.clone();
        let worker = std::thread::spawn(move || {
            assert_eq!(worker_queue.lock().unwrap().next(), Some(0));
            ready_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            assert_eq!(worker_queue.lock().unwrap().next(), Some(999));
            assert_eq!(worker_queue.lock().unwrap().next(), None);
        });
        ready_rx.recv().unwrap();
        for chapter in 1..=999 {
            assert!(!queue.lock().unwrap().submit(chapter));
        }
        release_tx.send(()).unwrap();
        worker.join().unwrap();
        assert!(queue.lock().unwrap().submit(1000));
    }
}
