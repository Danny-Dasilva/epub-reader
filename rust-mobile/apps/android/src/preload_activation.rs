//! Keep a freshly constructed preload worker idle until its request is adopted.
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::{Receiver, SyncSender, sync_channel}};

pub fn channel() -> (SyncSender<bool>, Receiver<bool>) { sync_channel(1) }

pub fn wait(receiver: Receiver<bool>, alive: &AtomicBool) -> bool {
    receiver.recv() == Ok(true) && alive.load(Ordering::Acquire)
}

#[cfg(test)]
#[path = "preload_workers.rs"]
mod workers;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{Arc, mpsc}, thread, time::Duration};

    #[test]
    fn rejected_pending_worker_releases_installation_barrier() {
        let registry = Arc::new(workers::Registry::default());
        let permit = registry.worker().unwrap();
        let (sender, receiver) = channel();
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let worker = thread::spawn(move || {
            let _permit = permit;
            assert!(!wait(receiver, &worker_alive));
        });
        let barrier = registry.installation().unwrap();
        let (done, result) = mpsc::channel();
        let waiter = thread::spawn(move || { barrier.wait().unwrap(); done.send(()).unwrap(); });
        assert!(result.recv_timeout(Duration::from_millis(30)).is_err());
        alive.store(false, Ordering::Release);
        sender.send(false).unwrap();
        result.recv_timeout(Duration::from_secs(1)).unwrap();
        worker.join().unwrap();
        waiter.join().unwrap();
    }

    #[test]
    fn worker_waits_for_acceptance_and_honors_cancellation() {
        let (sender, receiver) = channel();
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let (done, result) = mpsc::channel();
        let thread = thread::spawn(move || done.send(wait(receiver, &worker_alive)).unwrap());
        assert!(result.recv_timeout(Duration::from_millis(30)).is_err());
        sender.send(true).unwrap();
        assert!(result.recv_timeout(Duration::from_secs(1)).unwrap());
        thread.join().unwrap();

        let (sender, receiver) = channel();
        alive.store(false, Ordering::Release);
        sender.send(true).unwrap();
        assert!(!wait(receiver, &alive));
        let (sender, receiver) = channel();
        sender.send(false).unwrap();
        assert!(!wait(receiver, &AtomicBool::new(true)));
        let (sender, receiver) = channel();
        drop(sender);
        assert!(!wait(receiver, &AtomicBool::new(true)));
    }
}
