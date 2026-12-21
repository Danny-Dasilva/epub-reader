//! Cancellation-aware, one-request-at-a-time handoff for the experimental
//! alignment worker. A currently executing model call is not preemptible.
use std::{sync::{atomic::{AtomicBool, Ordering}, mpsc::{Receiver, SyncSender, RecvTimeoutError, TrySendError}}, time::Duration};

#[cfg(test)]
#[path = "pcm_queue.rs"]
mod pcm_queue_for_test;

fn running(alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire)
}

/// Mark a scoped worker as finished even when it unwinds. The consumer can
/// then report a broken pipeline instead of waiting forever for first audio.
pub struct FinishFlag<'a>(pub &'a AtomicBool);
impl Drop for FinishFlag<'_> {
    fn drop(&mut self) { self.0.store(true, Ordering::Release); }
}

pub fn wait_first_write(rx: &Receiver<()>, alive: &AtomicBool, allowed: &AtomicBool, worker_done: &AtomicBool) -> bool {
    while running(alive, allowed) && !worker_done.load(Ordering::Acquire) {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(()) => return running(alive, allowed),
            Err(RecvTimeoutError::Timeout) => {},
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
    false
}

pub fn send<T>(tx: &SyncSender<T>, mut value: T, alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    while running(alive, allowed) {
        match tx.try_send(value) {
            Ok(()) => return true,
            Err(TrySendError::Disconnected(_)) => return false,
            Err(TrySendError::Full(back)) => { value = back; std::thread::sleep(Duration::from_millis(10)); }
        }
    }
    false
}

pub fn receive<T>(rx: &Receiver<T>, alive: &AtomicBool, allowed: &AtomicBool) -> Option<T> {
    while running(alive, allowed) {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(value) => return running(alive, allowed).then_some(value),
            Err(RecvTimeoutError::Timeout) => {},
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, mpsc::{channel, sync_channel}};

    use super::pcm_queue_for_test as pcm_queue;

    #[test]
    fn cancellation_while_loader_is_running_discards_its_result() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (entered, entered_rx) = channel();
        let (release, release_rx) = channel();
        let (tx, rx) = sync_channel(1);
        let (a, b) = (alive.clone(), allowed.clone());
        let handle = std::thread::spawn(move || {
            entered.send(()).unwrap();
            release_rx.recv().unwrap();
            send(&tx, 7, &a, &b)
        });
        entered_rx.recv().unwrap();
        alive.store(false, Ordering::Release);
        release.send(()).unwrap();
        assert!(!handle.join().unwrap());
        assert_eq!(receive(&rx, &alive, &allowed), None);
    }

    #[test]
    fn blocked_handoff_cancels_and_disconnects_without_deadlock() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (tx, rx) = sync_channel(1);
        tx.send(1).unwrap();
        let (a, b) = (alive.clone(), allowed.clone());
        let handle = std::thread::spawn(move || send(&tx, 2, &a, &b));
        allowed.store(false, Ordering::Release);
        assert!(!handle.join().unwrap());
        assert_eq!(rx.recv().unwrap(), 1);
    }

    #[test]
    fn request_response_preserves_pcm_and_reports_loader_failure() {
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        let (requests, rx) = sync_channel(1);
        let (tx, responses) = sync_channel(1);
        std::thread::scope(|scope| {
            let (worker_alive, worker_allowed) = (&alive, &allowed);
            scope.spawn(move || {
                let pcm: Vec<f32> = receive(&rx, worker_alive, worker_allowed).unwrap();
                assert!(send(&tx, (pcm, Err::<(), _>("model unavailable")), worker_alive, worker_allowed));
            });
            assert!(send(&requests, vec![0.1, 0.2], &alive, &allowed));
            let (pcm, result) = receive(&responses, &alive, &allowed).unwrap();
            assert_eq!(pcm, [0.1, 0.2]);
            assert_eq!(result, Err("model unavailable"));
        });
    }

    #[test]
    fn disconnected_channels_return_immediately() {
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        let (tx, rx) = sync_channel::<usize>(1);
        drop(rx);
        assert!(!send(&tx, 1, &alive, &allowed));
        let (tx, rx) = sync_channel::<usize>(1);
        drop(tx);
        assert_eq!(receive(&rx, &alive, &allowed), None);
    }

    #[test]
    fn rendezvous_allows_next_synthesis_while_prior_alignment_runs() {
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        let (tx, rx) = sync_channel(0);
        let (entered, entered_rx) = channel();
        let (release, release_rx) = channel();
        std::thread::scope(|scope| {
            let (worker_alive, worker_allowed) = (&alive, &allowed);
            scope.spawn(move || {
                let (metadata, pcm) = receive(&rx, worker_alive, worker_allowed).unwrap();
                entered.send(()).unwrap();
                release_rx.recv().unwrap();
                assert_eq!(metadata, 7);
                assert_eq!(pcm, vec![0.25f32, -0.5]);
                assert_eq!(receive(&rx, worker_alive, worker_allowed), Some((8, vec![1.])));
            });
            assert!(send(&tx, (7, vec![0.25, -0.5]), &alive, &allowed));
            entered_rx.recv().unwrap();
            // This represents generating the next sentence before releasing
            // the prior alignment; otherwise this test deadlocks.
            let next = (8, vec![1.]);
            release.send(()).unwrap();
            assert!(send(&tx, next, &alive, &allowed));
        });
    }

    #[test]
    fn first_write_gate_waits_before_next_synthesis_and_unblocks_on_failure() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (signal, wait) = sync_channel(1);
        let (resumed, seen) = channel();
        let (a, b) = (alive.clone(), allowed.clone());
        let worker = std::thread::spawn(move || {
            let result = receive(&wait, &a, &b);
            resumed.send(result).unwrap();
        });
        assert!(seen.recv_timeout(Duration::from_millis(40)).is_err());
        signal.send(()).unwrap();
        assert_eq!(seen.recv_timeout(Duration::from_secs(1)).unwrap(), Some(()));
        worker.join().unwrap();

        let (signal, wait) = sync_channel::<()>(1);
        let (a, b) = (alive.clone(), allowed.clone());
        let worker = std::thread::spawn(move || receive(&wait, &a, &b));
        allowed.store(false, Ordering::Release);
        assert_eq!(worker.join().unwrap(), None);
        drop(signal);
    }

    #[test]
    fn first_write_gate_unblocks_if_alignment_worker_unwinds() {
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        let done = AtomicBool::new(false);
        let (_tx, rx) = sync_channel(1);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let _finish = FinishFlag(&done);
                let _ = std::panic::catch_unwind(|| panic!("simulated model worker panic"));
            }).join().unwrap();
            assert!(!wait_first_write(&rx, &alive, &allowed, &done));
        });
    }

    #[test]
    fn over_twenty_second_pcm_can_follow_the_first_write_gate() {
        // The production aligner may refuse the audio, but the output path
        // must still carry the complete sentence without word metadata.
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        let (jobs, requests) = sync_channel(0);
        let (output, events) = sync_channel(2);
        let frames = 24_000 * 20 + 1;
        std::thread::scope(|scope| {
            let (worker_alive, worker_allowed) = (&alive, &allowed);
            scope.spawn(move || {
                let pcm: Vec<f32> = receive(&requests, worker_alive, worker_allowed).unwrap();
                assert!(pcm_queue::sentence(&output, Vec::<()>::new(), &pcm, worker_alive));
            });
            scope.spawn(|| assert!(send(&jobs, vec![0.125; frames], &alive, &allowed)));
            match events.recv().unwrap().unwrap() {
                pcm_queue::Event::Begin { metadata, frames: count } => {
                    assert!(metadata.is_empty());
                    assert_eq!(count, frames);
                }
                _ => panic!("expected sentence metadata"),
            }
            let mut seen = 0;
            while seen < frames {
                match events.recv().unwrap().unwrap() {
                    pcm_queue::Event::Pcm(chunk) => {
                        assert!(chunk.iter().all(|&sample| sample == 0.125));
                        seen += chunk.len();
                    }
                    _ => panic!("unexpected metadata"),
                }
            }
            assert_eq!(seen, frames);
        });
    }

    #[test]
    fn ordered_error_follows_accepted_audio() {
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        let (tx, rx) = sync_channel(0);
        std::thread::scope(|scope| {
            let (worker_alive, worker_allowed) = (&alive, &allowed);
            scope.spawn(move || {
                assert_eq!(receive(&rx, worker_alive, worker_allowed), Some(Ok::<_, &str>(vec![0.5f32])));
                assert_eq!(receive(&rx, worker_alive, worker_allowed), Some(Err("synthesis failure")));
            });
            assert!(send(&tx, Ok(vec![0.5]), &alive, &allowed));
            assert!(send(&tx, Err("synthesis failure"), &alive, &allowed));
        });
    }

    #[test]
    fn alignment_handoff_preserves_sentence_metadata_and_pcm_before_failure() {
        use pcm_queue::Event;
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        let (jobs, requests) = sync_channel::<Result<(usize, Vec<f32>), String>>(0);
        let (output, events) = sync_channel(2);
        std::thread::scope(|scope| {
            let (worker_alive, worker_allowed) = (&alive, &allowed);
            scope.spawn(move || {
                while let Some(job) = receive(&requests, worker_alive, worker_allowed) {
                    match job {
                        Ok((sentence, pcm)) => {
                            // Pretend CTC returned an interval from this exact
                            // sentence; forward both together, as the worker does.
                            let metadata = (sentence, 1usize..pcm.len());
                            if !pcm_queue::sentence(&output, metadata, &pcm, worker_alive) { break; }
                        }
                        Err(error) => { let _ = pcm_queue::error(&output, error, worker_alive); break; }
                    }
                }
            });
            scope.spawn(|| {
                assert!(send(&jobs, Ok((4, vec![0.1, 0.2, 0.3])), &alive, &allowed));
                assert!(send(&jobs, Ok((5, vec![-0.5, 0.8])), &alive, &allowed));
                assert!(send(&jobs, Err("synthesis failed".into()), &alive, &allowed));
            });
            for (sentence, expected) in [(4, vec![0.1, 0.2, 0.3]), (5, vec![-0.5, 0.8])] {
                match events.recv().unwrap().unwrap() {
                    Event::Begin { metadata, frames } => {
                        assert_eq!(metadata, (sentence, 1..expected.len()));
                        assert_eq!(frames, expected.len());
                    }
                    _ => panic!("missing sentence metadata"),
                }
                match events.recv().unwrap().unwrap() {
                    Event::Pcm(pcm) => assert_eq!(pcm, expected),
                    _ => panic!("missing ordered PCM"),
                }
            }
            assert!(matches!(events.recv().unwrap(), Err(error) if error == "synthesis failed"));
        });
    }
}
