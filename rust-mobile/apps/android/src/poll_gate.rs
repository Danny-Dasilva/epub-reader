//! Fence delayed playback work to the current session.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// A deferred sample may update the reader only while its playback session
/// remains both current and live. Completion invalidates the same Arc without
/// necessarily replacing it.
pub fn is_live_session(current: &Arc<AtomicBool>, sampled: &Arc<AtomicBool>) -> bool {
    Arc::ptr_eq(current, sampled) && sampled.load(Ordering::Acquire)
}

/// A deferred idle task must not act on a session replaced by navigation or
/// another playback request. The caller also checks the current voice choice.
pub fn is_completed_idle(current: &Arc<AtomicBool>, completed: &Arc<AtomicBool>, playing: bool) -> bool {
    Arc::ptr_eq(current, completed) && !playing && !completed.load(Ordering::Acquire)
}

/// Explicit UI cancellation changes identity as well as clearing liveness.
/// The audio worker can also clear liveness when it fails, so completion must
/// still be able to report errors for the current identity.
pub fn cancel_session(current: &mut Arc<AtomicBool>) {
    current.store(false, Ordering::Release);
    *current = Arc::new(AtomicBool::new(false));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_idle_work_rejects_replaced_or_running_sessions() {
        let completed = Arc::new(AtomicBool::new(false));
        assert!(is_completed_idle(&completed, &completed, false));
        assert!(!is_completed_idle(&completed, &completed, true));
        let replacement = Arc::new(AtomicBool::new(false));
        assert!(!is_completed_idle(&replacement, &completed, false));
        completed.store(true, Ordering::Release);
        assert!(!is_completed_idle(&completed, &completed, false));
    }

    #[test]
    fn completed_session_rejects_an_in_flight_sample() {
        use std::sync::mpsc;

        let session = Arc::new(AtomicBool::new(true));
        let (sampled_tx, sampled_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = mpsc::channel();
        let sampled_session = session.clone();
        let worker = std::thread::spawn(move || {
            // The sample was taken while playback was live but its foreground
            // application is delayed until after playback completion.
            assert!(sampled_session.load(Ordering::Acquire));
            sampled_tx.send(()).unwrap();
            resume_rx.recv().unwrap();
            sampled_session
        });
        sampled_rx.recv().unwrap();
        session.store(false, Ordering::Release);
        let mut active_word = None;
        let mut status = "Playback finished.";
        resume_tx.send(()).unwrap();
        let stale = worker.join().unwrap();
        if is_live_session(&session, &stale) {
            active_word = Some(1..5);
            status = "Playing.";
        }
        assert_eq!(active_word, None);
        assert_eq!(status, "Playback finished.");
    }

    #[test]
    fn session_guard_accepts_only_the_current_live_epoch() {
        let current = Arc::new(AtomicBool::new(true));
        let old = Arc::new(AtomicBool::new(true));
        assert!(is_live_session(&current, &current.clone()));
        assert!(!is_live_session(&current, &old));
        current.store(false, Ordering::Release);
        assert!(!is_live_session(&current, &current));
    }

    #[test]
    fn ui_cancellation_invalidates_completion_but_worker_failure_keeps_identity() {
        let mut current = Arc::new(AtomicBool::new(true));
        let cancelled = current.clone();
        cancel_session(&mut current);
        assert!(!cancelled.load(Ordering::Acquire));
        assert!(!Arc::ptr_eq(&current, &cancelled));

        let failed = Arc::new(AtomicBool::new(true));
        let completion = failed.clone();
        failed.store(false, Ordering::Release);
        assert!(Arc::ptr_eq(&failed, &completion));
    }
}
