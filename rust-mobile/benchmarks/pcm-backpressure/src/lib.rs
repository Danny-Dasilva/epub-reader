//! Host tests for Android's bounded PCM queue and cancellation wake.
use std::sync::{atomic::{AtomicBool, Ordering}, Mutex};

// Exercise the Android modules directly, including their adapted
// legacy queue tests and the session-ownership tests.
#[path = "../../../apps/android/src/pcm_queue.rs"]
pub mod candidate_pcm_queue;
pub use candidate_pcm_queue as pcm_queue;
#[path = "../../../apps/android/src/active_queue.rs"]
pub mod candidate_active_queue;
#[path = "../../../apps/android/src/sentence_stage.rs"]
pub mod candidate_sentence_stage;
#[path = "../../../apps/android/src/phonon_long_stream.rs"]
pub mod candidate_phonon_long_stream;

pub struct Session {
    alive: AtomicBool,
    // This is the sole sender. Dropping it wakes every receiver rather than
    // delivering a single cancellation message to just one waiter.
    signal: Mutex<Option<flume::Sender<()>>>,
    cancelled: flume::Receiver<()>,
}

impl Default for Session {
    fn default() -> Self {
        let (signal, cancelled) = flume::unbounded();
        Self { alive: AtomicBool::new(true), signal: Mutex::new(Some(signal)), cancelled }
    }
}

impl Session {
    pub fn is_alive(&self) -> bool { self.alive.load(Ordering::Acquire) }

    pub fn cancel(&self) {
        self.alive.store(false, Ordering::Release);
        // No signal clones escape this structure. Poisoning does not prevent
        // cancellation, since a blocked audio producer must still be woken.
        self.signal.lock().unwrap_or_else(|error| error.into_inner()).take();
    }

    pub fn send<T>(&self, sender: &flume::Sender<T>, event: T) -> bool {
        if !self.is_alive() { return false; }
        let event = match sender.try_send(event) {
            Ok(()) => return self.is_alive(),
            Err(flume::TrySendError::Disconnected(_)) => return false,
            Err(flume::TrySendError::Full(event)) => event,
        };
        let sent = flume::Selector::new()
            .recv(&self.cancelled, |_| false)
            .send(sender, event, |result| result.is_ok())
            .wait();
        // A send can race cancellation. The receiver must also check the
        // session immediately before presenting an event.
        sent && self.is_alive()
    }

    pub fn receive<T>(&self, receiver: &flume::Receiver<T>) -> Option<T> {
        if !self.is_alive() { return None; }
        match receiver.try_recv() {
            Ok(event) => return self.is_alive().then_some(event),
            Err(flume::TryRecvError::Disconnected) => return None,
            Err(flume::TryRecvError::Empty) => {}
        }
        let event = flume::Selector::new()
            .recv(&self.cancelled, |_| None)
            .recv(receiver, |result| result.ok())
            .wait();
        self.is_alive().then_some(event).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{Arc, Barrier, mpsc}, thread, time::Duration};

    #[test]
    fn full_queue_wakes_on_receive_and_preserves_pcm_and_terminal_error() {
        let session = Arc::new(Session::default());
        let (tx, rx) = flume::bounded(1);
        assert!(session.send(&tx, Ok::<_, &str>(vec![0.25f32; 12_000])));
        let producer_session = session.clone();
        let worker = thread::spawn(move || producer_session.send(&tx, Err("synthesis failed")));
        assert_eq!(session.receive(&rx).unwrap().unwrap(), vec![0.25f32; 12_000]);
        assert_eq!(session.receive(&rx), Some(Err("synthesis failed")));
        assert!(worker.join().unwrap());
    }

    #[test]
    fn cancel_wakes_all_full_queue_senders_and_is_idempotent() {
        let session = Arc::new(Session::default());
        let (tx, _rx) = flume::bounded(1);
        tx.send(0).unwrap();
        let barrier = Arc::new(Barrier::new(5));
        let (done_tx, done_rx) = mpsc::channel();
        let workers: Vec<_> = (1..=4).map(|value| {
            let (session, tx, barrier, done_tx) = (session.clone(), tx.clone(), barrier.clone(), done_tx.clone());
            thread::spawn(move || { barrier.wait(); done_tx.send(session.send(&tx, value)).unwrap(); })
        }).collect();
        barrier.wait();
        session.cancel();
        session.cancel();
        for _ in 0..4 { assert!(!done_rx.recv_timeout(Duration::from_secs(2)).unwrap()); }
        for worker in workers { worker.join().unwrap(); }
    }

    #[test]
    fn cancelled_old_epoch_never_cancels_new_epoch() {
        let old = Arc::new(Session::default());
        let new = Session::default();
        let (old_tx, _old_rx) = flume::bounded(1);
        old_tx.send(1).unwrap();
        let worker = { let old = old.clone(); thread::spawn(move || old.send(&old_tx, 2)) };
        old.cancel();
        assert!(!worker.join().unwrap());
        let (new_tx, new_rx) = flume::bounded(1);
        assert!(new.send(&new_tx, 3));
        assert_eq!(new.receive(&new_rx), Some(3));
        assert!(new.is_alive());
    }

    #[test]
    fn disconnect_wakes_waiter_and_cancelled_receiver_discards_queued_pcm() {
        let session = Arc::new(Session::default());
        let (tx, rx) = flume::bounded(1);
        tx.send(1).unwrap();
        let worker = { let session = session.clone(); thread::spawn(move || session.send(&tx, 2)) };
        drop(rx);
        assert!(!worker.join().unwrap());
        let (tx, rx) = flume::bounded(1);
        tx.send(9).unwrap();
        session.cancel();
        assert_eq!(session.receive(&rx), None);
    }

    #[test]
    fn cancel_wakes_an_empty_receiver_without_dropping_sender() {
        let session = Arc::new(Session::default());
        let (tx, rx) = flume::bounded::<i32>(1);
        let barrier = Arc::new(Barrier::new(2));
        let (done_tx, done_rx) = mpsc::channel();
        let worker = {
            let (session, barrier) = (session.clone(), barrier.clone());
            thread::spawn(move || { barrier.wait(); done_tx.send(session.receive(&rx)).unwrap(); })
        };
        barrier.wait();
        session.cancel();
        assert_eq!(done_rx.recv_timeout(Duration::from_secs(2)).unwrap(), None);
        // Keep the sender alive until after the observation so disconnect does
        // not masquerade as cancellation waking the empty receiver.
        drop(tx);
        worker.join().unwrap();
    }

    #[test]
    fn cancel_racing_full_queue_drain_never_exposes_pcm_after_cancellation() {
        for _ in 0..500 {
            let session = Arc::new(Session::default());
            let (tx, rx) = flume::bounded(1);
            tx.send(0).unwrap();
            let barrier = Arc::new(Barrier::new(2));
            let worker = {
                let (session, barrier) = (session.clone(), barrier.clone());
                thread::spawn(move || { barrier.wait(); session.send(&tx, 1) })
            };
            barrier.wait();
            session.cancel();
            // Regardless of whether a sender races through, a cancelled
            // session's consumer never returns a queued event.
            assert_eq!(session.receive(&rx), None);
            assert!(!worker.join().unwrap());
        }
    }
}
