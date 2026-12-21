//! Interruptible backoff for transient chapter-preparation retries.
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::{Receiver, RecvTimeoutError}};
use std::time::Duration;

/// Wake early on replanning or cancellation; return false once the worker
/// should stop. A timeout simply permits the next retry.
pub fn wait(wake: &Receiver<()>, alive: &AtomicBool, timeout: Duration) -> bool {
    if !alive.load(Ordering::Acquire) { return false; }
    let connected = !matches!(wake.recv_timeout(timeout), Err(RecvTimeoutError::Disconnected));
    connected && alive.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, mpsc};
    use std::thread;

    #[test]
    fn timeout_and_replan_allow_retry() {
        let (tx, rx) = mpsc::sync_channel(1);
        let alive = AtomicBool::new(true);
        assert!(wait(&rx, &alive, Duration::ZERO));
        tx.send(()).unwrap();
        assert!(wait(&rx, &alive, Duration::from_secs(1)));
    }

    #[test]
    fn cancellation_wakes_waiter_and_disconnect_stops_it() {
        let (tx, rx) = mpsc::sync_channel(1);
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let worker = thread::spawn(move || wait(&rx, &worker_alive, Duration::from_secs(2)));
        alive.store(false, Ordering::Release);
        let _ = tx.send(());
        assert!(!worker.join().unwrap());
        let (tx, rx) = mpsc::sync_channel(1);
        drop(tx);
        assert!(!wait(&rx, &AtomicBool::new(true), Duration::from_secs(1)));
    }
}
