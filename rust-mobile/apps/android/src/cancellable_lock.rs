//! Acquire a mutex without keeping a cancelled playback job alive behind an
//! uninterruptible model inference or an older output session.
use std::{sync::{atomic::{AtomicBool, Ordering}, Mutex, MutexGuard, TryLockError}, time::Duration};

const RETRY: Duration = Duration::from_millis(25);

/// `wait` returns false on cancellation, or true after the given timeout.
/// A live holder is never interrupted and poisoned locks remain errors.
pub fn acquire<'a, T>(lock: &'a Mutex<T>, alive: &AtomicBool,
    mut wait: impl FnMut(Duration) -> bool) -> Result<Option<MutexGuard<'a, T>>, ()> {
    loop {
        if !alive.load(Ordering::Acquire) { return Ok(None); }
        match lock.try_lock() {
            Ok(guard) => return if alive.load(Ordering::Acquire) { Ok(Some(guard)) } else { Ok(None) },
            Err(TryLockError::Poisoned(_)) => return Err(()),
            Err(TryLockError::WouldBlock) => if !wait(RETRY) { return Ok(None); },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{mpsc, Arc}, thread, time::Instant};

    #[test]
    fn cancellation_releases_waiter_without_waiting_for_holder() {
        let lock = Arc::new(Mutex::new(()));
        let held = lock.lock().unwrap();
        let alive = Arc::new(AtomicBool::new(true));
        let (ready_tx, ready_rx) = mpsc::channel();
        let (wake_tx, wake_rx) = mpsc::channel::<()>();
        let (worker_lock, worker_alive) = (lock.clone(), alive.clone());
        let worker = thread::spawn(move || {
            acquire(&worker_lock, &worker_alive, |duration| {
                let _ = ready_tx.send(());
                matches!(wake_rx.recv_timeout(duration), Err(mpsc::RecvTimeoutError::Timeout))
            }).unwrap().is_none()
        });
        ready_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        let start = Instant::now();
        alive.store(false, Ordering::Release);
        drop(wake_tx);
        assert!(worker.join().unwrap());
        assert!(start.elapsed() < Duration::from_secs(1));
        drop(held);
    }

    #[test]
    fn released_voice_does_not_release_output_session() {
        let session = Arc::new(Mutex::new(()));
        let voice = Mutex::new(());
        let first = session.lock().unwrap();
        drop(voice.lock().unwrap());
        let alive = Arc::new(AtomicBool::new(true));
        let (ready_tx, ready_rx) = mpsc::channel();
        let (acquired_tx, acquired_rx) = mpsc::channel();
        let (other_session, other_alive) = (session.clone(), alive.clone());
        let worker = thread::spawn(move || {
            let _guard = acquire(&other_session, &other_alive, |d| {
                let _ = ready_tx.send(());
                thread::sleep(d);
                true
            }).unwrap().unwrap();
            acquired_tx.send(()).unwrap();
        });
        ready_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(acquired_rx.try_recv().is_err());
        drop(first);
        acquired_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn cancelled_or_poisoned_lock_never_yields_a_guard() {
        let lock = Arc::new(Mutex::new(()));
        let alive = AtomicBool::new(false);
        assert!(acquire(&lock, &alive, |_| panic!("unexpected wait")).unwrap().is_none());
        let other = lock.clone();
        let _ = thread::spawn(move || { let _guard = other.lock().unwrap(); panic!("poison"); }).join();
        alive.store(true, Ordering::Release);
        assert!(acquire(&lock, &alive, |_| true).is_err());
    }
}
