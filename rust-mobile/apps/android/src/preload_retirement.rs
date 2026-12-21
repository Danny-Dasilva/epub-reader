//! Linearize the choice of a preload ticket with a request to stop after the
//! current ticket. An already-started ticket may finish; no later one starts.
use std::sync::Mutex;

#[derive(Default)]
pub struct Retirement(Mutex<bool>);

impl Retirement {
    pub fn retire(&self) -> bool {
        let Ok(mut retired) = self.0.lock() else { return false; };
        *retired = true;
        true
    }

    pub fn retired(&self) -> bool {
        self.0.lock().map(|retired| *retired).unwrap_or(true)
    }

    /// The callback only selects a ticket; it must not perform inference.
    pub fn next<T>(&self, select: impl FnOnce() -> Option<T>) -> Option<T> {
        let retired = self.0.lock().ok()?;
        if *retired { None } else { select() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{mpsc, Arc}, thread, time::Duration};

    #[test]
    fn retirement_prevents_future_tickets_without_cancelling_current_work() {
        let gate = Retirement::default();
        assert_eq!(gate.next(|| Some(1)), Some(1));
        assert!(gate.retire());
        assert!(gate.retired());
        assert_eq!(gate.next(|| panic!("must not schedule after retirement")), None::<()>);
    }

    #[test]
    fn retirement_waits_for_ticket_selection_then_fences_the_next_one() {
        let gate = Arc::new(Retirement::default());
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let selecting = gate.clone();
        let worker = thread::spawn(move || selecting.next(|| {
            entered_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(1)).unwrap();
            Some(7)
        }));
        entered_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        let retiring = gate.clone();
        let (done_tx, done_rx) = mpsc::channel();
        let retire = thread::spawn(move || { done_tx.send(retiring.retire()).unwrap(); });
        assert!(done_rx.recv_timeout(Duration::from_millis(30)).is_err());
        release_tx.send(()).unwrap();
        assert_eq!(worker.join().unwrap(), Some(7));
        assert!(done_rx.recv_timeout(Duration::from_secs(1)).unwrap());
        retire.join().unwrap();
        assert_eq!(gate.next(|| Some(8)), None);
    }
}
