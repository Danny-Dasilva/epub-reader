//! Experimental, bounded additional sentence lookahead for benchmark builds.
use std::{sync::{atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError}}, time::Duration};
use super::pcm_queue;

// The only additional retained whole-sentence PCM has at most this capacity.
// Existing queue, current inference output, metadata, models, allocator overhead,
// and AudioTrack remain outside this cap.
pub const MAX_STAGED_BYTES: usize = 8 * 24_000 * std::mem::size_of::<f32>();

pub enum Work<M> {
    Sentence { metadata: M, pcm: Vec<f32>, done: Option<mpsc::Sender<bool>> },
    Error(String),
}

fn running(alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire)
}
fn send<M>(tx: &SyncSender<Work<M>>, mut work: Work<M>, alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    while running(alive, allowed) {
        match tx.try_send(work) {
            Ok(()) => return true,
            Err(TrySendError::Disconnected(_)) => return false,
            Err(TrySendError::Full(back)) => { work = back; std::thread::sleep(Duration::from_millis(10)); }
        }
    }
    false
}

pub fn sentence<M>(tx: &SyncSender<Work<M>>, metadata: M, pcm: Vec<f32>, alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    // A long or over-allocated sentence may be handed off, but generation of
    // the next sentence must wait until its complete PCM has left the stage.
    // Measure allocation capacity rather than length to retain a real bound.
    let over_cap = pcm.capacity().checked_mul(std::mem::size_of::<f32>()).is_none_or(|size| size > MAX_STAGED_BYTES);
    let (done_tx, done_rx) = mpsc::channel();
    if !send(tx, Work::Sentence { metadata, pcm, done: over_cap.then_some(done_tx) }, alive, allowed) { return false; }
    if !over_cap { return true; }
    while running(alive, allowed) {
        match done_rx.recv_timeout(Duration::from_millis(20)) {
            Ok(result) => return result && running(alive, allowed),
            Err(RecvTimeoutError::Timeout) => {},
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
    false
}

pub fn error<M>(tx: &SyncSender<Work<M>>, error: String, alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    send(tx, Work::Error(error), alive, allowed)
}

pub fn forward<M>(rx: Receiver<Work<M>>, tx: pcm_queue::Sender<M>, alive: &AtomicBool, allowed: &AtomicBool) {
    while running(alive, allowed) {
        let work = match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(work) => work,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match work {
            Work::Sentence { metadata, pcm, done } => {
                let ok = pcm_queue::sentence(&tx, metadata, &pcm, alive);
                // An oversized allocation must be released before its ack
                // allows the next inference to begin.
                drop(pcm);
                if let Some(done) = done { let _ = done.send(ok); }
                if !ok { break; }
            }
            Work::Error(error) => { let _ = pcm_queue::error(&tx, error, alive); break; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn extra_stage_starts_next_inference_and_preserves_pcm_order() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (requests, work) = mpsc::sync_channel(0);
        let (_cancel, out, rx) = pcm_queue::test_channel(1);
        let (a,b) = (alive.clone(), allowed.clone());
        let forwarder = std::thread::spawn(move || forward(work, out, &a, &b));
        let input: Vec<f32> = (0..pcm_queue::CHUNK_FRAMES * 3).map(|n| n as f32).collect();
        let expected = input.clone();
        assert!(sentence(&requests, 7, input, &alive, &allowed));
        // Only one slot in output: producer has returned while the forwarder
        // cannot yet have submitted the complete sentence.
        match rx.recv().unwrap().unwrap() {
            pcm_queue::Event::Begin { metadata, frames } => { assert_eq!(metadata, 7); assert_eq!(frames, expected.len()); },
            _ => panic!("missing metadata"),
        }
        drop(requests);
        let mut collected = Vec::new();
        while let Ok(event) = rx.recv() {
            match event.unwrap() { pcm_queue::Event::Pcm(pcm) => collected.extend(pcm), _ => panic!("extra metadata") }
        }
        forwarder.join().unwrap();
        assert_eq!(collected, expected);
    }

    #[test]
    fn overallocated_sentence_waits_for_forwarding_and_cancels() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (requests, work) = mpsc::sync_channel(0);
        let (cancel, out, rx) = pcm_queue::test_channel(1);
        let (a,b) = (alive.clone(), allowed.clone());
        let forwarder = std::thread::spawn(move || forward(work, out, &a, &b));
        let (a,b) = (alive.clone(), allowed.clone());
        let (result, result_rx) = mpsc::channel();
        let producer = std::thread::spawn(move || {
            let mut pcm = Vec::with_capacity(MAX_STAGED_BYTES / 4 + 1);
            pcm.extend([0.2; 24_000]);
            result.send(sentence(&requests, (), pcm, &a, &b)).unwrap();
        });
        assert!(matches!(rx.recv().unwrap(), Ok(pcm_queue::Event::Begin { .. })));
        // Keep the output queue full so the over-cap transfer cannot finish.
        assert!(result_rx.recv_timeout(Duration::from_millis(100)).is_err());
        alive.store(false, Ordering::Release);
        drop(cancel);
        assert!(!result_rx.recv_timeout(Duration::from_secs(2)).unwrap());
        drop(rx);
        producer.join().unwrap();
        forwarder.join().unwrap();
    }

    #[test]
    fn error_follows_all_previous_pcm() {
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        let (requests, work) = mpsc::sync_channel(0);
        let (_cancel, out, rx) = pcm_queue::test_channel(8);
        std::thread::scope(|scope| {
            scope.spawn(|| forward(work, out, &alive, &allowed));
            assert!(sentence(&requests, 1, vec![0.25; 25], &alive, &allowed));
            assert!(error(&requests, "failed".into(), &alive, &allowed));
            assert!(matches!(rx.recv().unwrap(), Ok(pcm_queue::Event::Begin { .. })));
            assert!(matches!(rx.recv().unwrap(), Ok(pcm_queue::Event::Pcm(pcm)) if pcm == vec![0.25; 25]));
            assert!(matches!(rx.recv().unwrap(), Err(e) if e == "failed"));
        });
    }

    #[test]
    fn dropped_output_unblocks_a_full_stage_without_faking_success() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (requests, work) = mpsc::sync_channel(0);
        let (_cancel, out, rx) = pcm_queue::test_channel(1);
        let (a,b) = (alive.clone(), allowed.clone());
        let forwarder = std::thread::spawn(move || forward(work, out, &a, &b));
        let (a,b) = (alive.clone(), allowed.clone());
        let producer = std::thread::spawn(move || {
            let mut pcm = Vec::with_capacity(MAX_STAGED_BYTES / 4 + 1);
            pcm.extend([0.5; 24_000]);
            sentence(&requests, (), pcm, &a, &b)
        });
        assert!(matches!(rx.recv().unwrap(), Ok(pcm_queue::Event::Begin { .. })));
        drop(rx);
        allowed.store(false, Ordering::Release);
        assert!(!producer.join().unwrap());
        forwarder.join().unwrap();
    }
}
