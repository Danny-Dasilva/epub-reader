//! Cancellation-aware transport for sentence metadata and bounded PCM chunks.
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(test)]
#[path = "job_wait.rs"]
mod job_wait_for_test;
#[cfg(test)]
#[path = "deferred_align_gate.rs"]
mod deferred_align_gate_for_test;
#[cfg(test)]
#[path = "aligned_prebuffer.rs"]
mod aligned_prebuffer_for_test;
#[cfg(all(test, not(any(feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer"))))]
use aligned_prebuffer_for_test as aligned_prebuffer;
#[cfg(any(feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer"))]
use super::aligned_prebuffer;

// At 24 kHz this is 500 ms, or 48,000 bytes of mono f32 PCM.
pub const CHUNK_FRAMES: usize = 12_000;
// Allow the producer to start synthesizing the next sentence while several
// seconds remain queued. At 24 kHz this caps PCM in the channel at eight
// seconds (768,000 bytes); metadata events also occupy slots. This does not
// include the producer's current whole-sentence PCM or AudioTrack buffers.
pub const QUEUE_SLOTS: usize = 16;

pub enum Event<M> {
    Begin { metadata: M, frames: usize },
    Pcm(Vec<f32>),
}

/// A session owns the only cancellation sender. Closing it broadcasts to all
/// producers and the consumer, including waiters registering concurrently.
pub struct Sender<M> {
    data: flume::Sender<Result<Event<M>, String>>,
    cancelled: flume::Receiver<()>,
}
impl<M> Clone for Sender<M> {
    fn clone(&self) -> Self { Self { data: self.data.clone(), cancelled: self.cancelled.clone() } }
}
pub struct Receiver<M> {
    data: flume::Receiver<Result<Event<M>, String>>,
    cancelled: flume::Receiver<()>,
}
pub fn channel<M>(capacity: usize, cancelled: flume::Receiver<()>) -> (Sender<M>, Receiver<M>) {
    let (tx, rx) = flume::bounded(capacity);
    (Sender { data: tx, cancelled: cancelled.clone() }, Receiver { data: rx, cancelled })
}
#[cfg(test)]
impl<M> Sender<M> {
    fn send(&self, event: Result<Event<M>, String>) -> Result<(), flume::SendError<Result<Event<M>, String>>> { self.data.send(event) }
}
#[cfg(test)]
impl<M> Receiver<M> {
    pub(crate) fn recv(&self) -> Result<Result<Event<M>, String>, flume::RecvError> { self.data.recv() }
    pub(crate) fn recv_timeout(&self, timeout: std::time::Duration) -> Result<Result<Event<M>, String>, flume::RecvTimeoutError> { self.data.recv_timeout(timeout) }
}
#[cfg(test)]
pub(crate) fn test_channel<M>(capacity: usize) -> (flume::Sender<()>, Sender<M>, Receiver<M>) {
    let (cancel, cancelled) = flume::bounded(0);
    let (tx, rx) = channel(capacity, cancelled);
    (cancel, tx, rx)
}

/// Wait for the next queued item, but let the consumer release its output
/// promptly if the session is cancelled while synthesis is still running.
/// Model inference itself can remain in progress; this only bounds the wait
/// before the consumer begins its existing cleanup path.
pub fn receive<M>(
    receiver: &Receiver<M>,
    alive: &AtomicBool,
) -> Option<Result<Event<M>, String>> {
    if !alive.load(Ordering::Acquire) { return None; }
    let event = match receiver.data.try_recv() {
        Ok(event) => Some(event),
        Err(flume::TryRecvError::Disconnected) => None,
        Err(flume::TryRecvError::Empty) => flume::Selector::new()
            .recv(&receiver.cancelled, |_| None)
            .recv(&receiver.data, |result| result.ok())
            .wait(),
    };
    alive.load(Ordering::Acquire).then_some(event).flatten()
}

/// A timeout is distinct from a closed queue. Recheck cancellation after selection.
#[cfg(any(not(feature = "benchmark"), feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer", test))]
pub enum TimedReceive<M> {
    Item(Result<Event<M>, String>),
    Timeout,
    Closed,
    Cancelled,
}

#[cfg(any(not(feature = "benchmark"), feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer", test))]
pub fn receive_timeout<M>(receiver: &Receiver<M>, alive: &AtomicBool, timeout: std::time::Duration) -> TimedReceive<M> {
    if !alive.load(Ordering::Acquire) { return TimedReceive::Cancelled; }
    let result = flume::Selector::new()
        .recv(&receiver.cancelled, |_| TimedReceive::Cancelled)
        .recv(&receiver.data, |result| match result {
            Ok(event) => TimedReceive::Item(event),
            Err(_) => TimedReceive::Closed,
        })
        .wait_timeout(timeout)
        .unwrap_or(TimedReceive::Timeout);
    if alive.load(Ordering::Acquire) { result } else { TimedReceive::Cancelled }
}

/// Keep a bounded prefix of real PCM and replay the original events in order.
/// The wait starts after the first producer event has arrived.
#[cfg(any(not(feature = "benchmark"), test))]
pub fn collect_startup<M>(
    receiver: &Receiver<M>, alive: &AtomicBool, first: Result<Event<M>, String>,
    target_frames: usize, max_wait: std::time::Duration, mut keep_waiting: impl FnMut() -> bool,
    mut on_pcm: impl FnMut(usize),
) -> (std::collections::VecDeque<Result<Event<M>, String>>, usize) {
    const MAX_EVENTS: usize = 64;
    let started = std::time::Instant::now();
    let mut events = std::collections::VecDeque::new();
    let mut frames = 0usize;
    let mut next = Some(first);
    while alive.load(Ordering::Acquire) {
        let item = if let Some(first) = next.take() { first } else {
            let remaining = max_wait.saturating_sub(started.elapsed());
            if remaining.is_zero() || !keep_waiting() { break; }
            match receive_timeout(receiver, alive, remaining.min(std::time::Duration::from_millis(20))) {
                TimedReceive::Item(item) => item,
                TimedReceive::Timeout => continue,
                TimedReceive::Closed | TimedReceive::Cancelled => break,
            }
        };
        if let Ok(Event::Pcm(pcm)) = &item {
            frames = frames.saturating_add(pcm.len());
            on_pcm(frames);
        }
        let failed = item.is_err();
        events.push_back(item);
        if failed || frames >= target_frames || events.len() >= MAX_EVENTS { break; }
    }
    (events, frames)
}

/// Collect at most two complete aligned sentences or eight PCM chunks after
/// the first queue item. The caller replays well-formed FIFO events before
/// receiving again; malformed events become an error. A deadline, cancellation,
/// disconnect, unaligned sentence, or error releases the wait; no audio or
/// timeline lock is held here.
#[cfg(any(any(feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer"), test))]
pub struct Prebuffer<M> {
    pub events: std::collections::VecDeque<Result<Event<M>, String>>,
    pub reason: aligned_prebuffer::Reason,
    pub frames: usize,
    pub complete: usize,
}

#[cfg(any(any(feature = "benchmark-phonon-aligned-prebuffer", feature = "benchmark-default-phonon-prebuffer", feature = "benchmark-sky-prebuffer"), test))]
pub fn collect_prebuffer<M>(receiver: &Receiver<M>, alive: &AtomicBool,
    first: Result<Event<M>, String>, timeout: std::time::Duration,
    aligned: impl Fn(&M, usize) -> bool) -> Prebuffer<M> {
    use aligned_prebuffer::{Gate, Reason};
    let mut gate = Gate::default();
    let mut events = std::collections::VecDeque::new();
    let deadline = std::time::Instant::now().checked_add(timeout);
    let mut next = Some(first);
    let reason = loop {
        if !alive.load(Ordering::Acquire) { break Reason::Cancelled; }
        let item = if let Some(item) = next.take() { item } else {
            let Some(remaining) = deadline.and_then(|end| end.checked_duration_since(std::time::Instant::now())) else { break Reason::Timeout; };
            if remaining.is_zero() { break Reason::Timeout; }
            // Recheck liveness even if a caller clears it before the shared
            // cancellation sender is dropped. A stalled producer must not
            // make Stop wait for the entire ten-second prebuffer deadline.
            match receive_timeout(receiver, alive, remaining.min(std::time::Duration::from_millis(20))) {
                TimedReceive::Item(item) => item,
                TimedReceive::Timeout => continue,
                TimedReceive::Closed => break Reason::Closed,
                TimedReceive::Cancelled => break Reason::Cancelled,
            }
        };
        let stop = match &item {
            Ok(Event::Begin { metadata, frames }) => gate.begin(*frames, aligned(metadata, *frames)),
            Ok(Event::Pcm(pcm)) => gate.pcm(pcm.len()),
            Err(_) => Some(Reason::Error),
        };
        // Malformed internal order or chunk sizes are not safe to forward as
        // speech. Keep earlier valid audio FIFO, then surface an error instead
        // of submitting the invalid event. Unaligned but well-formed metadata
        // is preserved for the normal sentence-level fallback.
        if stop == Some(Reason::Invalid) {
            events.push_back(Err("Invalid aligned prebuffer sequence".into()));
        } else {
            events.push_back(item);
        }
        if let Some(reason) = stop { break reason; }
    };
    Prebuffer { events, reason, frames: gate.frames(), complete: gate.complete() }
}

/// Close the output after the consumer finishes. A synthesis error happens
/// after all previously queued PCM, so let the sink present that audio before
/// reporting the error. Output errors and cancellation still stop immediately.
/// The callback may block while draining and must itself observe cancellation.
/// Return true only for a completed, still-live session.
pub fn finish_output(
    started: bool,
    alive: &AtomicBool,
    failed: bool,
    output_failed: bool,
    stop: impl FnOnce(bool),
) -> bool {
    if started {
        stop(alive.load(Ordering::Acquire) && !output_failed);
    }
    // `alive` represents external cancellation. Clearing it for an internal
    // error makes the service waiter discard the error as a cancelled job.
    !failed && alive.load(Ordering::Acquire)
}

fn send<M>(
    sender: &Sender<M>,
    event: Result<Event<M>, String>,
    alive: &AtomicBool,
) -> bool {
    if !alive.load(Ordering::Acquire) { return false; }
    let event = match sender.data.try_send(event) {
        Ok(()) => return alive.load(Ordering::Acquire),
        Err(flume::TrySendError::Disconnected(_)) => return false,
        Err(flume::TrySendError::Full(event)) => event,
    };
    let sent = flume::Selector::new()
        .recv(&sender.cancelled, |_| false)
        .send(&sender.data, event, |result| result.is_ok())
        .wait();
    sent && alive.load(Ordering::Acquire)
}

pub fn error<M>(
    sender: &Sender<M>,
    error: String,
    alive: &AtomicBool,
) -> bool {
    send(sender, Err(error), alive)
}

/// The caller holds the full sentence for alignment; only the transport itself
/// is bounded. Metadata is emitted exactly once before its PCM. Treat empty
/// output as an error: a zero-frame Begin could otherwise be persisted as the
/// last spoken sentence despite having produced no audio.
pub fn sentence<M>(
    sender: &Sender<M>,
    metadata: M,
    pcm: &[f32],
    alive: &AtomicBool,
) -> bool {
    sentence_observed(sender, metadata, pcm, alive, || {})
}

/// The observer runs only after metadata was accepted by the PCM channel.
/// A downstream stage can then distinguish a discarded sentence from one
/// whose Begin event is already owned by the output worker.
pub fn sentence_observed<M>(
    sender: &Sender<M>, metadata: M, pcm: &[f32], alive: &AtomicBool,
    on_begin: impl FnOnce(),
) -> bool {
    if pcm.is_empty() {
        let _ = error(sender, "Speech synthesis produced no audio".into(), alive);
        return false;
    }
    // Do not queue a partial sentence or its timeline if the backend emitted
    // a NaN/infinity. AudioTrack behavior for such samples is not reliable,
    // and presenting a partial sentence would also advance highlight/progress
    // as if the unplayable samples had been submitted.
    for chunk in pcm.chunks(CHUNK_FRAMES) {
        // The full sentence may be large. Check cancellation between bounded
        // scan blocks rather than delaying a stop until the whole scan ends.
        if !alive.load(Ordering::Acquire) {
            return false;
        }
        if chunk.iter().any(|sample| !sample.is_finite()) {
            let _ = error(sender, "Speech synthesis produced invalid audio".into(), alive);
            return false;
        }
    }
    if !send(
        sender,
        Ok(Event::Begin {
            metadata,
            frames: pcm.len(),
        }),
        alive,
    ) {
        return false;
    }
    on_begin();
    for chunk in pcm.chunks(CHUNK_FRAMES) {
        if !alive.load(Ordering::Acquire) || !send(sender, Ok(Event::Pcm(chunk.to_vec())), alive) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Arc, time::Duration};

    #[test]
    fn aligned_prebuffer_replays_two_sentences_in_exact_fifo_order() {
        use aligned_prebuffer::Reason;
        let (_cancel, tx, rx) = test_channel(8);
        let alive = AtomicBool::new(true);
        tx.send(Ok(Event::Begin { metadata: true, frames: 2 })).unwrap_or_else(|_| panic!("begin"));
        tx.send(Ok(Event::Pcm(vec![0.1, 0.2]))).unwrap_or_else(|_| panic!("pcm"));
        tx.send(Ok(Event::Begin { metadata: true, frames: 1 })).unwrap_or_else(|_| panic!("begin"));
        tx.send(Ok(Event::Pcm(vec![0.3]))).unwrap_or_else(|_| panic!("pcm"));
        tx.send(Ok(Event::Pcm(vec![0.4]))).unwrap_or_else(|_| panic!("after buffer"));
        let first = receive(&rx, &alive).unwrap();
        let mut got = collect_prebuffer(&rx, &alive, first, Duration::from_secs(1), |aligned, _| *aligned);
        assert_eq!((got.reason, got.frames, got.complete), (Reason::Target, 3, 2));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Begin { metadata: true, frames: 2 })));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Pcm(v)) if v == [0.1, 0.2]));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Begin { metadata: true, frames: 1 })));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Pcm(v)) if v == [0.3]));
        assert!(got.events.is_empty());
        assert!(matches!(receive(&rx, &alive).unwrap(), Ok(Event::Pcm(v)) if v == [0.4]));
    }

    #[test]
    fn aligned_prebuffer_releases_one_sentence_at_end_of_book() {
        use aligned_prebuffer::Reason;
        let (_cancel, tx, rx) = test_channel(4);
        let alive = AtomicBool::new(true);
        tx.send(Ok(Event::Begin { metadata: true, frames: 1 })).unwrap_or_else(|_| panic!("begin"));
        tx.send(Ok(Event::Pcm(vec![0.5]))).unwrap_or_else(|_| panic!("pcm"));
        drop(tx);
        let first = receive(&rx, &alive).unwrap();
        let got = collect_prebuffer(&rx, &alive, first, Duration::from_secs(1), |aligned, _| *aligned);
        assert_eq!((got.reason, got.frames, got.complete, got.events.len()), (Reason::Closed, 1, 1, 2));
    }

    #[test]
    fn aligned_prebuffer_timeout_and_unaligned_fallback_preserve_metadata() {
        use aligned_prebuffer::Reason;
        let (_cancel, tx, rx) = test_channel(4);
        let alive = AtomicBool::new(true);
        tx.send(Ok(Event::Begin { metadata: true, frames: 1 })).unwrap_or_else(|_| panic!("begin"));
        tx.send(Ok(Event::Pcm(vec![0.5]))).unwrap_or_else(|_| panic!("pcm"));
        let first = receive(&rx, &alive).unwrap();
        let mut got = collect_prebuffer(&rx, &alive, first, Duration::from_millis(20), |aligned, _| *aligned);
        assert_eq!((got.reason, got.frames, got.complete), (Reason::Timeout, 1, 1));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Begin { metadata: true, frames: 1 })));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Pcm(v)) if v == [0.5]));
        let mut got = collect_prebuffer(&rx, &alive, Ok(Event::Begin { metadata: false, frames: 1 }), Duration::from_secs(1), |aligned, _| *aligned);
        assert_eq!(got.reason, Reason::Unaligned);
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Begin { metadata: false, frames: 1 })));
    }

    #[test]
    fn aligned_prebuffer_cancellation_interrupts_a_timed_receive() {
        use aligned_prebuffer::Reason;
        let (cancel, _tx, rx) = test_channel(1);
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let (entered, ready) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            entered.send(()).unwrap();
            collect_prebuffer(&rx, &worker_alive, Ok(Event::Begin { metadata: true, frames: 1 }),
                Duration::from_secs(60), |aligned, _| *aligned)
        });
        ready.recv().unwrap();
        alive.store(false, Ordering::Release);
        drop(cancel);
        assert_eq!(worker.join().unwrap().reason, Reason::Cancelled);
    }

    #[test]
    fn aligned_prebuffer_observes_liveness_even_if_signal_remains_open() {
        use aligned_prebuffer::Reason;
        let (_cancel, _tx, rx) = test_channel(1);
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let (entered, ready) = std::sync::mpsc::channel();
        let (done, result) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            entered.send(()).unwrap();
            let buffered = collect_prebuffer(&rx, &worker_alive, Ok(Event::Begin { metadata: true, frames: 1 }),
                Duration::from_secs(60), |aligned, _| *aligned);
            done.send(buffered.reason).unwrap();
        });
        ready.recv().unwrap();
        std::thread::sleep(Duration::from_millis(30));
        alive.store(false, Ordering::Release);
        assert_eq!(result.recv_timeout(Duration::from_secs(1)).unwrap(), Reason::Cancelled);
        worker.join().unwrap();
    }

    #[test]
    fn aligned_prebuffer_bounds_pcm_and_keeps_tail_in_the_queue() {
        use aligned_prebuffer::Reason;
        let (_cancel, tx, rx) = test_channel(12);
        let alive = AtomicBool::new(true);
        tx.send(Ok(Event::Begin { metadata: true, frames: 9 * CHUNK_FRAMES })).unwrap_or_else(|_| panic!("begin"));
        for value in 0..9 {
            tx.send(Ok(Event::Pcm(vec![value as f32; CHUNK_FRAMES]))).unwrap_or_else(|_| panic!("pcm"));
        }
        let first = receive(&rx, &alive).unwrap();
        let mut got = collect_prebuffer(&rx, &alive, first, Duration::from_secs(1), |aligned, _| *aligned);
        assert_eq!((got.reason, got.frames, got.complete, got.events.len()), (Reason::Capacity, 8 * CHUNK_FRAMES, 0, 9));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Begin { frames, .. }) if frames == 9 * CHUNK_FRAMES));
        for value in 0..8 {
            assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Pcm(pcm)) if pcm.len() == CHUNK_FRAMES && pcm.iter().all(|x| *x == value as f32)));
        }
        assert!(matches!(receive(&rx, &alive).unwrap(), Ok(Event::Pcm(pcm)) if pcm.len() == CHUNK_FRAMES && pcm.iter().all(|x| *x == 8.0)));
    }

    #[test]
    fn aligned_prebuffer_preserves_queued_error_after_accepted_audio() {
        use aligned_prebuffer::Reason;
        let (_cancel, tx, rx) = test_channel(4);
        let alive = AtomicBool::new(true);
        tx.send(Ok(Event::Begin { metadata: true, frames: 1 })).unwrap_or_else(|_| panic!("begin"));
        tx.send(Ok(Event::Pcm(vec![0.5]))).unwrap_or_else(|_| panic!("pcm"));
        tx.send(Err("synthetic failure".into())).unwrap_or_else(|_| panic!("error"));
        let first = receive(&rx, &alive).unwrap();
        let mut got = collect_prebuffer(&rx, &alive, first, Duration::from_secs(1), |aligned, _| *aligned);
        assert_eq!((got.reason, got.frames, got.complete), (Reason::Error, 1, 1));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Begin { .. })));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Pcm(v)) if v == [0.5]));
        assert!(matches!(got.events.pop_front().unwrap(), Err(error) if error == "synthetic failure"));
    }

    #[test]
    fn aligned_prebuffer_rejects_malformed_pcm_after_prior_valid_audio() {
        use aligned_prebuffer::Reason;
        let (_cancel, tx, rx) = test_channel(4);
        let alive = AtomicBool::new(true);
        tx.send(Ok(Event::Begin { metadata: true, frames: 2 })).unwrap_or_else(|_| panic!("begin"));
        tx.send(Ok(Event::Pcm(vec![0.5]))).unwrap_or_else(|_| panic!("pcm"));
        tx.send(Ok(Event::Pcm(vec![0.6, 0.7]))).unwrap_or_else(|_| panic!("bad pcm"));
        let first = receive(&rx, &alive).unwrap();
        let mut got = collect_prebuffer(&rx, &alive, first, Duration::from_secs(1), |aligned, _| *aligned);
        assert_eq!(got.reason, Reason::Invalid);
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Begin { .. })));
        assert!(matches!(got.events.pop_front().unwrap(), Ok(Event::Pcm(v)) if v == [0.5]));
        assert!(matches!(got.events.pop_front().unwrap(), Err(error) if error == "Invalid aligned prebuffer sequence"));
    }

    #[test]
    fn two_queued_sentences_keep_separate_alignment_reservations() {
        use super::deferred_align_gate_for_test::{Gate, Key};
        let gate = Gate::with_capacity(2);
        let first_key = Key { chapter: 1, sentence: 2 };
        let second_key = Key { chapter: 1, sentence: 3 };
        let first = gate.reserve(first_key).unwrap();
        let second = gate.reserve(second_key).unwrap();
        let (cancel, tx, rx) = test_channel(6);
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        assert!(sentence(&tx, (first_key, first.clone()), &[0.2, 0.3], &alive));
        assert!(sentence(&tx, (second_key, second.clone()), &[0.4], &alive));
        match receive(&rx, &alive).unwrap().unwrap() {
            Event::Begin { metadata: (key, token), frames } => {
                assert_eq!(frames, 2);
                assert!(gate.register(&token, key, 0));
            }
            Event::Pcm(_) => panic!("metadata must precede PCM"),
        }
        assert!(matches!(receive(&rx, &alive), Some(Ok(Event::Pcm(_)))));
        match receive(&rx, &alive).unwrap().unwrap() {
            Event::Begin { metadata: (key, token), frames } => {
                assert_eq!(frames, 1);
                assert!(gate.register(&token, key, 2));
            }
            Event::Pcm(_) => panic!("metadata must precede PCM"),
        }
        assert!(matches!(receive(&rx, &alive), Some(Ok(Event::Pcm(_)))));
        assert_eq!(gate.resolve_wait(&first, &alive, &allowed), Some(0));
        assert_eq!(gate.resolve_wait(&second, &alive, &allowed), Some(2));
        gate.release(&first);
        assert_eq!(gate.resolve_wait(&second, &alive, &allowed), Some(2));
        drop(cancel);
    }

    #[test]
    fn queued_old_begin_cannot_claim_a_new_same_sentence_reservation() {
        use super::deferred_align_gate_for_test::{Gate, Key};
        let gate = Gate::default();
        let key = Key { chapter: 1, sentence: 2 };
        let old = gate.reserve(key).unwrap();
        let (cancel, tx, rx) = test_channel(3);
        let alive = AtomicBool::new(true);
        let allowed = AtomicBool::new(true);
        assert!(sentence(&tx, (key, old.clone()), &[0.2], &alive));
        // The queued Begin is delayed while alignment gives up waiting for it.
        assert_eq!(gate.resolve_wait(&old, &alive, &allowed), None);
        let replacement = gate.reserve(key).unwrap();
        match receive(&rx, &alive).unwrap().unwrap() {
            Event::Begin { metadata: (actual_key, token), frames } => {
                assert_eq!(frames, 1);
                assert!(!gate.register(&token, actual_key, 10));
            }
            Event::Pcm(_) => panic!("metadata must precede PCM"),
        }
        assert_eq!(replacement.start(), None);
        assert!(gate.register(&replacement, key, 20));
        assert_eq!(replacement.start(), Some(20));
        assert!(matches!(receive(&rx, &alive), Some(Ok(Event::Pcm(_)))));
        drop(cancel);
    }

    #[test]
    fn cancelled_consumer_releases_output_while_producer_is_still_live() {
        let (cancel, tx, rx) = test_channel::<()>(1);
        let alive = Arc::new(AtomicBool::new(true));
        let consumer_alive = alive.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (cleanup_tx, cleanup_rx) = std::sync::mpsc::channel();
        let consumer = std::thread::spawn(move || {
            ready_tx.send(()).unwrap();
            assert!(receive(&rx, &consumer_alive).is_none());
            // Match the worker's existing cleanup decision after its receive
            // loop. A cancelled output must stop without draining.
            assert!(!finish_output(true, &consumer_alive, false, false, |drain| {
                cleanup_tx.send(drain).unwrap();
            }));
        });
        ready_rx.recv().unwrap();
        alive.store(false, Ordering::Release);
        drop(cancel);
        let cleanup = cleanup_rx.recv_timeout(Duration::from_secs(2));
        // Keep the sender open until after the assertion's observation: a
        // blocking recv would otherwise wake merely because it disconnected.
        drop(tx);
        consumer.join().unwrap();
        assert_eq!(cleanup.unwrap(), false);
    }

    #[test]
    fn receive_preserves_fifo_errors_and_stops_on_disconnect_or_cancel() {
        let (_cancel, tx, rx) = test_channel(3);
        let alive = AtomicBool::new(true);
        tx.send(Ok(Event::Begin { metadata: 7, frames: 1 })).unwrap();
        tx.send(Ok(Event::Pcm(vec![0.5]))).unwrap();
        tx.send(Err("synthesis failed".to_owned())).unwrap();
        assert!(matches!(receive(&rx, &alive), Some(Ok(Event::Begin { metadata: 7, frames: 1 }))));
        assert!(matches!(receive(&rx, &alive), Some(Ok(Event::Pcm(pcm))) if pcm == [0.5]));
        assert!(matches!(receive(&rx, &alive), Some(Err(error)) if error == "synthesis failed"));
        drop(tx);
        assert!(receive(&rx, &alive).is_none());

        let (_cancel, tx, rx) = test_channel::<()>(1);
        tx.send(Ok(Event::Pcm(vec![1.0]))).unwrap();
        alive.store(false, Ordering::Release);
        assert!(receive(&rx, &alive).is_none(), "cancelled queued PCM must not be presented");
    }

    #[test]
    fn ordered_audio_is_bounded_and_bit_exact() {
        let (_cancel, tx, rx) = test_channel(QUEUE_SLOTS);
        let pcm: Vec<f32> = (0..CHUNK_FRAMES * 3 + 7).map(|x| x as f32).collect();
        let expected = pcm.clone();
        let producer = std::thread::spawn(move || sentence(&tx, 42, &pcm, &AtomicBool::new(true)));
        match rx.recv().unwrap().unwrap() {
            Event::Begin { metadata, frames } => {
                assert_eq!(metadata, 42);
                assert_eq!(frames, expected.len());
            }
            _ => panic!("expected metadata"),
        }
        let mut received = Vec::new();
        while let Ok(message) = rx.recv() {
            match message.unwrap() {
                Event::Pcm(chunk) => {
                    assert!(chunk.len() <= CHUNK_FRAMES);
                    received.extend(chunk);
                }
                _ => panic!("unexpected metadata"),
            }
        }
        assert!(producer.join().unwrap());
        assert_eq!(received, expected);
    }

    #[test]
    fn a_future_sentence_warning_follows_earlier_pcm_in_the_queue() {
        let (_cancel, tx, rx) = test_channel(QUEUE_SLOTS);
        let alive = AtomicBool::new(true);
        assert!(sentence(&tx, (0, None::<&str>), &[0.1, 0.2], &alive));
        assert!(sentence(&tx, (1, Some("highlight unavailable")), &[0.3], &alive));
        assert!(matches!(rx.recv().unwrap(), Ok(Event::Begin { metadata: (0, None), frames: 2 })));
        assert!(matches!(rx.recv().unwrap(), Ok(Event::Pcm(pcm)) if pcm == [0.1, 0.2]));
        assert!(matches!(rx.recv().unwrap(), Ok(Event::Begin { metadata: (1, Some("highlight unavailable")), frames: 1 })));
        assert!(matches!(rx.recv().unwrap(), Ok(Event::Pcm(pcm)) if pcm == [0.3]));
    }

    #[test]
    fn cancellation_unblocks_a_full_queue() {
        let (cancel, tx, _rx) = test_channel(QUEUE_SLOTS);
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let worker = std::thread::spawn(move || {
            sentence(
                &tx,
                (),
                &vec![0.; CHUNK_FRAMES * (QUEUE_SLOTS + 2)],
                &worker_alive,
            )
        });
        std::thread::sleep(Duration::from_millis(30));
        alive.store(false, Ordering::Release);
        drop(cancel);
        assert!(!worker.join().unwrap());
    }

    #[test]
    fn producer_can_begin_next_sentence_before_first_is_consumed() {
        let (_cancel, tx, rx) = test_channel(QUEUE_SLOTS);
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let alive = AtomicBool::new(true);
            let first = vec![0.25; CHUNK_FRAMES * 8]; // four seconds
            if sentence(&tx, 0, &first, &alive) {
                started_tx.send(()).unwrap(); // next synthesis may now start
            }
        });
        let next_started = started_rx.recv_timeout(Duration::from_secs(2)).is_ok();
        drop(rx); // release the producer even if this assertion would fail
        worker.join().unwrap();
        assert!(
            next_started,
            "the first sentence exhausted the lookahead queue"
        );
    }

    #[test]
    fn empty_sentence_reports_error_and_does_not_advance_progress() {
        let (_cancel, tx, rx) = test_channel(QUEUE_SLOTS);
        assert!(!sentence(&tx, 7, &[], &AtomicBool::new(true)));
        drop(tx);
        let message = rx.recv().unwrap();
        assert!(matches!(message, Err(ref error) if error == "Speech synthesis produced no audio"));
        assert!(rx.recv().is_err());
    }

    #[test]
    fn nonfinite_sentence_is_rejected_before_metadata_or_audio() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let (_cancel, tx, rx) = test_channel(QUEUE_SLOTS);
            let mut pcm = vec![0.25; CHUNK_FRAMES + 1];
            // Place the bad sample after the first chunk so this catches an
            // implementation that sends an otherwise-valid prefix first.
            pcm[CHUNK_FRAMES] = bad;
            assert!(!sentence(&tx, 7, &pcm, &AtomicBool::new(true)));
            drop(tx);
            assert!(matches!(rx.recv().unwrap(), Err(ref error) if error == "Speech synthesis produced invalid audio"));
            assert!(rx.recv().is_err());
        }
    }

    #[test]
    fn cancelled_invalid_sentence_sends_neither_error_nor_audio() {
        let (_cancel, tx, rx) = test_channel(QUEUE_SLOTS);
        assert!(!sentence(&tx, 7, &[f32::NAN], &AtomicBool::new(false)));
        drop(tx);
        assert!(rx.recv().is_err());
    }

    #[test]
    fn disconnected_consumer_does_not_block_sender() {
        let (_cancel, tx, rx) = test_channel(QUEUE_SLOTS);
        drop(rx);
        assert!(!sentence(&tx, (), &[1.], &AtomicBool::new(true)));
        assert!(!error::<()>(&tx, "failure".into(), &AtomicBool::new(true)));
    }

    #[test]
    fn synthesis_error_drains_previously_accepted_audio_before_stopping() {
        let alive = AtomicBool::new(true);
        let completed = finish_output(true, &alive, true, false, |drain| {
            assert!(drain, "prior submitted PCM must be presented first");
            assert!(alive.load(Ordering::Acquire), "keep clock watcher active while draining");
        });
        assert!(!completed);
        assert!(alive.load(Ordering::Acquire), "failure must remain reportable");
    }

    #[test]
    fn sink_failure_and_cancellation_never_require_a_drain() {
        let alive = AtomicBool::new(true);
        assert!(!finish_output(true, &alive, true, true, |drain| assert!(!drain)));
        assert!(alive.load(Ordering::Acquire), "output failure must remain reportable");
        let cancelled = AtomicBool::new(false);
        assert!(!finish_output(true, &cancelled, false, false, |drain| assert!(!drain)));
        let cancelled_during_drain = AtomicBool::new(true);
        assert!(!finish_output(true, &cancelled_during_drain, false, false, |drain| {
            assert!(drain);
            cancelled_during_drain.store(false, Ordering::Release);
        }));
    }

    #[test]
    fn synthesis_failure_reaches_service_waiter_instead_of_becoming_cancellation() {
        use super::job_wait_for_test::{receive, Outcome};
        let alive = AtomicBool::new(true);
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(!finish_output(true, &alive, true, false, |drain| assert!(drain)));
        tx.send(Err::<(), _>("synthesis failed".to_string())).unwrap();
        assert_eq!(receive(&rx, &alive, None), Outcome::Value(Err("synthesis failed".into())));
    }

    #[test]
    fn startup_buffer_replays_metadata_and_pcm_in_order() {
        let (_cancel, sender, receiver) = test_channel(4);
        let alive = AtomicBool::new(true);
        assert!(sentence(&sender, 1, &[1., 2.], &alive));
        assert!(sentence(&sender, 2, &[3., 4.], &alive));
        let first = receive(&receiver, &alive).unwrap();
        let mut progress = Vec::new();
        let (mut events, frames) = collect_startup(&receiver, &alive, first, 2,
            std::time::Duration::from_secs(1), || true, |frames| progress.push(frames));
        assert_eq!(frames, 2);
        assert_eq!(progress, [2]);
        assert!(matches!(events.pop_front(), Some(Ok(Event::Begin { metadata: 1, frames: 2 }))));
        assert!(matches!(events.pop_front(), Some(Ok(Event::Pcm(pcm))) if pcm == [1., 2.]));
        assert!(events.is_empty());
        assert!(matches!(receive(&receiver, &alive), Some(Ok(Event::Begin { metadata: 2, frames: 2 }))));
    }

    #[test]
    fn startup_buffer_releases_a_short_book_or_a_changed_playback_request() {
        let (_cancel, sender, receiver) = test_channel(2);
        let alive = AtomicBool::new(true);
        assert!(sentence(&sender, (), &[1., 2.], &alive));
        drop(sender);
        let first = receive(&receiver, &alive).unwrap();
        let (events, frames) = collect_startup(&receiver, &alive, first, 96_000,
            std::time::Duration::from_secs(1), || true, |_| {});
        assert_eq!((events.len(), frames), (2, 2));
        let (_cancel, _sender, receiver) = test_channel(1);
        let (events, frames) = collect_startup(&receiver, &alive, Ok(Event::<()>::Pcm(vec![3.])),
            96_000, std::time::Duration::from_secs(1), || false, |_| {});
        assert_eq!((events.len(), frames), (1, 1));
    }

    #[test]
    fn cancelled_startup_does_not_replay_events() {
        let (_cancel, _sender, receiver) = test_channel(1);
        let (events, frames) = collect_startup(&receiver, &AtomicBool::new(false),
            Ok(Event::<()>::Pcm(vec![1.])), 96_000, std::time::Duration::from_secs(1), || true, |_| panic!("cancelled buffer"));
        assert_eq!((events.len(), frames), (0, 0));
    }
}
