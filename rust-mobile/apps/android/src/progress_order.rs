//! Shared revision ordering for background progress writes.
use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

pub fn reserve_if_alive(
    revisions: &Mutex<HashMap<String, u64>>,
    id: &str,
    alive: &AtomicBool,
) -> Option<u64> {
    let mut revisions = revisions.lock().ok()?;
    if !alive.load(Ordering::Acquire) {
        return None;
    }
    let revision = revisions.entry(id.to_owned()).or_default();
    *revision = revision.wrapping_add(1);
    Some(*revision)
}

pub fn is_current(revisions: &Mutex<HashMap<String, u64>>, id: &str, revision: u64) -> bool {
    revisions
        .lock()
        .ok()
        .and_then(|items| items.get(id).copied())
        == Some(revision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, mpsc};

    #[test]
    fn newer_ui_request_wins_over_older_tracker_waiting_for_disk() {
        let serial = Arc::new(Mutex::new(()));
        let revisions = Arc::new(Mutex::new(HashMap::new()));
        let committed = Arc::new(Mutex::new(Vec::new()));
        let guard = serial.lock().unwrap();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (s, r, c) = (serial.clone(), revisions.clone(), committed.clone());
        let tracker = std::thread::spawn(move || {
            let version = reserve_if_alive(&r, "book", &AtomicBool::new(true)).unwrap();
            ready_tx.send(()).unwrap();
            let _guard = s.lock().unwrap();
            if is_current(&r, "book", version) {
                c.lock().unwrap().push("old tracker");
            }
        });
        ready_rx.recv().unwrap();
        let ui_version = reserve_if_alive(&revisions, "book", &AtomicBool::new(true)).unwrap();
        drop(guard);
        tracker.join().unwrap();
        let _guard = serial.lock().unwrap();
        if is_current(&revisions, "book", ui_version) {
            committed.lock().unwrap().push("new UI");
        }
        assert_eq!(*committed.lock().unwrap(), ["new UI"]);
    }

    #[test]
    fn revisions_are_per_book() {
        let revisions = Mutex::new(HashMap::new());
        let alive = AtomicBool::new(true);
        let a = reserve_if_alive(&revisions, "a", &alive).unwrap();
        let b = reserve_if_alive(&revisions, "b", &alive).unwrap();
        reserve_if_alive(&revisions, "a", &alive).unwrap();
        assert!(!is_current(&revisions, "a", a));
        assert!(is_current(&revisions, "b", b));
    }

    #[test]
    fn cancelled_tracker_cannot_invalidate_a_new_ui_revision() {
        let revisions = Arc::new(Mutex::new(HashMap::new()));
        let alive = Arc::new(AtomicBool::new(true));
        let locked = revisions.lock().unwrap();
        let (r, flag) = (revisions.clone(), alive.clone());
        let tracker = std::thread::spawn(move || reserve_if_alive(&r, "book", &flag));
        alive.store(false, Ordering::Release);
        drop(locked);
        // The UI reserves after cancellation; regardless of lock acquisition
        // order the cancelled tracker cannot change the revision.
        let ui = reserve_if_alive(&revisions, "book", &AtomicBool::new(true)).unwrap();
        assert_eq!(tracker.join().unwrap(), None);
        assert!(is_current(&revisions, "book", ui));
    }

    #[test]
    fn cancellation_after_reservation_prevents_a_waiting_save() {
        let revisions = Arc::new(Mutex::new(HashMap::new()));
        let serial = Arc::new(Mutex::new(()));
        let alive = Arc::new(AtomicBool::new(true));
        let held = serial.lock().unwrap();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (r, s, flag) = (revisions.clone(), serial.clone(), alive.clone());
        let worker = std::thread::spawn(move || {
            let revision = reserve_if_alive(&r, "book", &flag).unwrap();
            ready_tx.send(()).unwrap();
            let _guard = s.lock().unwrap();
            flag.load(Ordering::Acquire) && is_current(&r, "book", revision)
        });
        ready_rx.recv().unwrap();
        alive.store(false, Ordering::Release);
        drop(held);
        assert!(!worker.join().unwrap());
    }
}
