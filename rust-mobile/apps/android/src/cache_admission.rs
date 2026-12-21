//! Serialize cache insertion with cancellation without holding a model lock.
use std::sync::{Mutex, atomic::{AtomicBool, Ordering}};

pub fn admit<T, R>(cache: &Mutex<T>, alive: &AtomicBool, insert: impl FnOnce(&mut T) -> R) -> Option<R> {
    let mut guard = cache.lock().ok()?;
    if !alive.load(Ordering::Acquire) { return None; }
    Some(insert(&mut guard))
}

pub fn cancel<T>(cache: &Mutex<T>, alive: &AtomicBool) {
    // A poisoned cache cannot admit entries, but cancellation must still be
    // visible to the worker in that case.
    let _guard = cache.lock();
    alive.store(false, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{Arc, mpsc}, thread, time::Duration};

    #[test]
    fn cancellation_waits_for_admission_and_fences_later_insertions() {
        let cache = Arc::new(Mutex::new(Vec::new()));
        let alive = Arc::new(AtomicBool::new(true));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let c = cache.clone(); let a = alive.clone();
        let insert = thread::spawn(move || admit(&c, &a, |entries| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            entries.push(1);
        }));
        entered_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        let (cancelled_tx, cancelled_rx) = mpsc::channel();
        let c = cache.clone(); let a = alive.clone();
        let stopper = thread::spawn(move || { cancel(&c, &a); cancelled_tx.send(()).unwrap(); });
        assert!(cancelled_rx.recv_timeout(Duration::from_millis(30)).is_err());
        release_tx.send(()).unwrap();
        assert_eq!(insert.join().unwrap(), Some(()));
        cancelled_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        stopper.join().unwrap();
        assert_eq!(admit(&cache, &alive, |entries| entries.push(2)), None);
        assert_eq!(*cache.lock().unwrap(), [1]);
    }

    #[test]
    fn cancellation_remains_visible_if_cache_was_poisoned() {
        let cache = Arc::new(Mutex::new(()));
        let c = cache.clone();
        let _ = thread::spawn(move || { let _guard = c.lock().unwrap(); panic!("poison test"); }).join();
        let alive = AtomicBool::new(true);
        cancel(&cache, &alive);
        assert!(!alive.load(Ordering::Acquire));
        assert_eq!(admit(&cache, &alive, |_| ()), None);
    }
}
