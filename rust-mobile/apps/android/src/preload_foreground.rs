//! Gate stopped-reader background synthesis while no reader activity is visible.
use std::sync::{atomic::{AtomicBool, Ordering}, Condvar, Mutex};
use std::time::Duration;

#[derive(Default)]
pub struct ForegroundGate {
    visible: AtomicBool,
    lock: Mutex<()>,
    changed: Condvar,
}

impl ForegroundGate {
    pub fn set_visible(&self, visible: bool) {
        // Serialize updates with the wait transition to prevent lost wakeups.
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.visible.store(visible, Ordering::Release);
        self.changed.notify_all();
    }

    pub fn visible(&self) -> bool { self.visible.load(Ordering::Acquire) }

    pub fn wait(&self, alive: &AtomicBool) -> bool {
        self.wait_while(alive, || true)
    }

    /// A retiring worker may leave the gate even if the activity stays hidden.
    pub fn wait_while(&self, alive: &AtomicBool, keep_waiting: impl Fn() -> bool) -> bool {
        let mut guard = match self.lock.lock() { Ok(guard) => guard, Err(_) => return false };
        while alive.load(Ordering::Acquire) && keep_waiting() && !self.visible() {
            // Cancellation has its own admission fence. A bounded wait ensures
            // it can release the installation barrier without a lifecycle event.
            guard = match self.changed.wait_timeout(guard, Duration::from_millis(200)) {
                Ok((guard, _)) => guard,
                Err(_) => return false,
            };
        }
        alive.load(Ordering::Acquire) && keep_waiting() && self.visible()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{Arc, mpsc}, thread};

    #[test]
    fn waits_until_visible_and_pauses_again_after_stop() {
        let gate = Arc::new(ForegroundGate::default());
        let alive = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel();
        let g = gate.clone(); let a = alive.clone();
        let worker = thread::spawn(move || tx.send(g.wait(&a)).unwrap());
        assert!(rx.recv_timeout(Duration::from_millis(30)).is_err());
        gate.set_visible(true);
        assert!(rx.recv_timeout(Duration::from_secs(1)).unwrap());
        worker.join().unwrap();
        gate.set_visible(false);
        assert!(!gate.visible());
        let (tx, rx) = mpsc::channel();
        let g = gate.clone(); let a = alive.clone();
        let worker = thread::spawn(move || tx.send(g.wait(&a)).unwrap());
        assert!(rx.recv_timeout(Duration::from_millis(30)).is_err());
        gate.set_visible(true);
        assert!(rx.recv_timeout(Duration::from_secs(1)).unwrap());
        worker.join().unwrap();
    }

    #[test]
    fn cancellation_releases_waiter_without_resume() {
        let gate = Arc::new(ForegroundGate::default());
        let alive = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel();
        let g = gate.clone(); let a = alive.clone();
        let worker = thread::spawn(move || tx.send(g.wait(&a)).unwrap());
        alive.store(false, Ordering::Release);
        assert!(!rx.recv_timeout(Duration::from_secs(1)).unwrap());
        worker.join().unwrap();
    }

    #[test]
    fn retirement_releases_hidden_worker_without_resume() {
        let gate = Arc::new(ForegroundGate::default());
        let alive = Arc::new(AtomicBool::new(true));
        let retired = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let reported = Arc::new(AtomicBool::new(false));
        let g = gate.clone(); let a = alive.clone(); let r = retired.clone();
        let worker = thread::spawn(move || tx.send(g.wait_while(&a, || {
            if !reported.swap(true, Ordering::AcqRel) { let _ = ready_tx.send(()); }
            !r.load(Ordering::Acquire)
        })).unwrap());
        ready_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        retired.store(true, Ordering::Release);
        assert!(!rx.recv_timeout(Duration::from_secs(1)).unwrap());
        assert!(alive.load(Ordering::Acquire));
        worker.join().unwrap();
    }
}
