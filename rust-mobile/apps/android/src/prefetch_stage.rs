//! Experimental bounded queue of complete synthesized sentences.
//! The budget accounts for queued PCM allocations and caller-supplied metadata;
//! the current inference, AudioTrack and the downstream PCM channel are extra.
use std::{
    sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError}},
    time::Duration,
};
#[cfg(feature = "reader-spooled-prefetch")]
use std::sync::atomic::AtomicU64;

const QUEUE_SLOTS: usize = 32;
#[cfg(feature = "reader-spooled-prefetch")]
const SPOOL_QUEUE_SLOTS: usize = 4096;
const POLL: Duration = Duration::from_millis(20);

#[cfg(feature = "reader-spooled-prefetch")]
#[path = "pcm_spool.rs"]
pub(crate) mod pcm_spool;

#[derive(Default)]
struct Budget { used: usize }
struct Shared {
    limit: usize, budget: Mutex<Budget>, released: Condvar,
    #[cfg(feature = "reader-spooled-prefetch")]
    spool: Option<pcm_spool::Spool>,
    #[cfg(feature = "reader-spooled-prefetch")]
    stats: Counters,
}
#[cfg(feature = "reader-spooled-prefetch")]
#[derive(Default)]
struct Counters { disk: AtomicU64, memory: AtomicU64, declined: AtomicU64, bypassed: AtomicU64, read_errors: AtomicU64 }
#[cfg(feature = "reader-spooled-prefetch")]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SpoolStats { pub disk: u64, pub memory: u64, pub declined: u64, pub bypassed: u64, pub read_errors: u64 }
#[cfg(feature = "reader-spooled-prefetch")]
pub struct StatsHandle(Arc<Shared>);
#[cfg(feature = "reader-spooled-prefetch")]
impl StatsHandle {
    pub fn snapshot(&self) -> SpoolStats {
        let counters = &self.0.stats;
        SpoolStats { disk: counters.disk.load(Ordering::Relaxed), memory: counters.memory.load(Ordering::Relaxed),
            declined: counters.declined.load(Ordering::Relaxed), bypassed: counters.bypassed.load(Ordering::Relaxed),
            read_errors: counters.read_errors.load(Ordering::Relaxed) }
    }
}
struct Permit { shared: Arc<Shared>, bytes: usize }
impl Drop for Permit {
    fn drop(&mut self) {
        if let Ok(mut budget) = self.shared.budget.lock() {
            budget.used = budget.used.saturating_sub(self.bytes);
            self.shared.released.notify_all();
        }
    }
}

enum Payload {
    Memory { pcm: Vec<f32>, _permit: Permit },
    #[cfg(feature = "reader-spooled-prefetch")]
    Disk(pcm_spool::Slot),
}
enum Work<M> {
    Sentence { metadata: M, payload: Payload, done: Option<mpsc::Sender<bool>> },
    Error(String),
}
pub struct Sender<M> { tx: SyncSender<Work<M>>, shared: Arc<Shared> }
pub struct Consumer<M> { rx: Receiver<Work<M>>, shared: Arc<Shared> }
#[cfg(feature = "reader-spooled-prefetch")]
pub fn stats_handle<M>(consumer: &Consumer<M>) -> StatsHandle { StatsHandle(consumer.shared.clone()) }

pub enum OutputResult { Complete, FailedBeforeBegin, FailedAfterBegin }

pub fn channel<M>(limit: usize) -> (Sender<M>, Consumer<M>) {
    let (tx, rx) = mpsc::sync_channel(QUEUE_SLOTS);
    let shared = Arc::new(Shared { limit, budget: Mutex::new(Budget::default()), released: Condvar::new(),
        #[cfg(feature = "reader-spooled-prefetch")]
        spool: None,
        #[cfg(feature = "reader-spooled-prefetch")]
        stats: Counters::default(),
    });
    (Sender { tx, shared: shared.clone() }, Consumer { rx, shared })
}
#[cfg(feature = "reader-spooled-prefetch")]
pub fn spooled_channel<M>(directory: &std::path::Path, memory_limit: usize, disk_limit: usize,
    metadata_limit: usize) -> std::io::Result<(Sender<M>, Consumer<M>)> {
    let spool = pcm_spool::Spool::new(directory, disk_limit, metadata_limit)?;
    let (tx, rx) = mpsc::sync_channel(SPOOL_QUEUE_SLOTS);
    let shared = Arc::new(Shared { limit: memory_limit, budget: Mutex::new(Budget::default()),
        released: Condvar::new(), spool: Some(spool), stats: Counters::default() });
    Ok((Sender { tx, shared: shared.clone() }, Consumer { rx, shared }))
}
fn running(alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire)
}
fn reserve(shared: &Arc<Shared>, bytes: usize, alive: &AtomicBool, allowed: &AtomicBool) -> Option<Permit> {
    if shared.limit == 0 { return None; }
    // An oversized sentence is allowed only alone and the producer waits for
    // it to leave the stage before starting the next inference.
    let accounted = bytes.min(shared.limit);
    let mut budget = shared.budget.lock().ok()?;
    while running(alive, allowed) {
        if budget.used <= shared.limit - accounted {
            budget.used += accounted;
            return Some(Permit { shared: shared.clone(), bytes: accounted });
        }
        budget = shared.released.wait_timeout(budget, POLL).ok()?.0;
    }
    None
}
fn send<M>(sender: &Sender<M>, mut work: Work<M>, alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    while running(alive, allowed) {
        // Serialize admission with output failure. Once the forwarder fences
        // the producer, it can enumerate all accepted but discarded work.
        let guard = match sender.shared.budget.lock() { Ok(guard) => guard, Err(_) => return false };
        if !running(alive, allowed) { drop(guard); return false; }
        let result = sender.tx.try_send(work);
        drop(guard);
        match result {
            Ok(()) => return true,
            Err(TrySendError::Disconnected(_)) => return false,
            Err(TrySendError::Full(returned)) => { work = returned; std::thread::sleep(POLL); }
        }
    }
    false
}
pub fn sentence<M>(sender: &Sender<M>, metadata: M, pcm: Vec<f32>, metadata_bytes: usize,
    alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    let bytes = pcm.capacity().checked_mul(std::mem::size_of::<f32>())
        .and_then(|n| n.checked_add(metadata_bytes)).unwrap_or(usize::MAX);
    let oversized = bytes > sender.shared.limit;
    // Queue near-term audio in memory. Spill only when it would otherwise
    // wait for the forwarder to release the existing budget.
    #[cfg(feature = "reader-spooled-prefetch")]
    let available_memory = if sender.shared.spool.is_some() && sender.shared.limit != 0
        && !oversized && running(alive, allowed)
    {
        let Ok(mut budget) = sender.shared.budget.lock() else { return false; };
        if budget.used <= sender.shared.limit - bytes {
            budget.used += bytes;
            Some(Permit { shared: sender.shared.clone(), bytes })
        } else {
            None
        }
    } else {
        None
    };
    #[cfg(not(feature = "reader-spooled-prefetch"))]
    let available_memory = None;
    #[cfg(feature = "reader-spooled-prefetch")]
    if let Some(spool) = sender.shared.spool.as_ref()
        .filter(|_| available_memory.is_none() && pcm.len() <= (8 * 1024 * 1024) / 4)
    {
        match spool.write(&pcm, metadata_bytes, alive, allowed) {
            Ok(Some(slot)) => {
                let sent = send(sender, Work::Sentence { metadata, payload: Payload::Disk(slot), done: None }, alive, allowed);
                if sent { sender.shared.stats.disk.fetch_add(1, Ordering::Relaxed); }
                return sent;
            }
            Ok(None) => return false,
            // On storage failure or an oversized sentence, retain the existing
            // bounded in-memory handoff rather than dropping spoken audio.
            Err(_) => { sender.shared.stats.declined.fetch_add(1, Ordering::Relaxed); },
        }
    }
    #[cfg(feature = "reader-spooled-prefetch")]
    if sender.shared.spool.is_some() && pcm.len() > (8 * 1024 * 1024) / 4 {
        sender.shared.stats.bypassed.fetch_add(1, Ordering::Relaxed);
    }
    let Some(permit) = available_memory.or_else(|| reserve(&sender.shared, bytes, alive, allowed))
        else { return false; };
    let (done, finished) = mpsc::channel();
    if !send(sender, Work::Sentence { metadata, payload: Payload::Memory { pcm, _permit: permit }, done: oversized.then_some(done) }, alive, allowed) { return false; }
    #[cfg(feature = "reader-spooled-prefetch")]
    sender.shared.stats.memory.fetch_add(1, Ordering::Relaxed);
    if !oversized { return true; }
    while running(alive, allowed) {
        match finished.recv_timeout(POLL) {
            Ok(ok) => return ok && running(alive, allowed),
            Err(RecvTimeoutError::Timeout) => {},
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
    false
}
pub fn error<M>(sender: &Sender<M>, error: String, alive: &AtomicBool, allowed: &AtomicBool) -> bool {
    send(sender, Work::Error(error), alive, allowed)
}
pub fn forward<M, K>(consumer: Consumer<M>, alive: &AtomicBool, allowed: &AtomicBool,
    identify: impl Fn(&M) -> K, mut output: impl FnMut(M, &[f32]) -> OutputResult,
    mut error: impl FnMut(String), mut discarded: impl FnMut(K)) {
    while running(alive, allowed) {
        let work = match consumer.rx.recv_timeout(POLL) {
            Ok(work) => work,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match work {
            Work::Sentence { metadata, payload, done } => {
                let key = identify(&metadata);
                let result = match &payload {
                    Payload::Memory { pcm, .. } => output(metadata, pcm),
                    #[cfg(feature = "reader-spooled-prefetch")]
                    Payload::Disk(slot) => match slot.read(alive, allowed) {
                        Ok(Some(pcm)) => output(metadata, &pcm),
                        Ok(None) => OutputResult::FailedBeforeBegin,
                        Err(cause) => {
                            consumer.shared.stats.read_errors.fetch_add(1, Ordering::Relaxed);
                            error(format!("Could not read queued speech: {cause}")); OutputResult::FailedBeforeBegin
                        }
                    },
                };
                let ok = matches!(result, OutputResult::Complete);
                // Fence the producer before releasing the budget. Otherwise a
                // waiter can enqueue another sentence while this failed
                // consumer is in the process of dropping its receiver.
                if !ok {
                    if let Ok(guard) = consumer.shared.budget.lock() {
                        allowed.store(false, Ordering::Release);
                        drop(guard);
                    } else { allowed.store(false, Ordering::Release); }
                }
                drop(payload);
                if let Some(done) = done { let _ = done.send(ok); }
                if !ok {
                    if matches!(result, OutputResult::FailedBeforeBegin) { discarded(key); }
                    while let Ok(work) = consumer.rx.try_recv() {
                        if let Work::Sentence { metadata, .. } = work { discarded(identify(&metadata)); }
                    }
                    break;
                }
            }
            Work::Error(message) => {
                // An error is terminal for this producer. Fence admission in
                // the same order as output failure so no later queued work
                // can disappear without its timeline entry being retired.
                if let Ok(guard) = consumer.shared.budget.lock() {
                    allowed.store(false, Ordering::Release);
                    drop(guard);
                } else { allowed.store(false, Ordering::Release); }
                while let Ok(work) = consumer.rx.try_recv() {
                    if let Work::Sentence { metadata, .. } = work { discarded(identify(&metadata)); }
                }
                error(message);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    #[test]
    fn prefetches_multiple_sentences_and_keeps_output_order() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let (tx, rx) = channel(1024);
        assert!(sentence(&tx, 1, vec![0.1; 8], 8, &alive, &allowed));
        assert!(sentence(&tx, 2, vec![0.2; 8], 8, &alive, &allowed));
        drop(tx);
        let mut received = Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |id, pcm| { received.push((id, pcm[0])); OutputResult::Complete }, |_| panic!("unexpected error"), |_| panic!("unexpected discard"));
        assert_eq!(received, [(1, 0.1), (2, 0.2)]);
    }
    #[test]
    fn cancellation_unblocks_budget_wait_and_releases_allocation() {
        let alive = Arc::new(AtomicBool::new(true)); let allowed = Arc::new(AtomicBool::new(true));
        let (tx, rx) = channel(32);
        assert!(sentence(&tx, 1, vec![0.; 8], 0, &alive, &allowed));
        let a=alive.clone(); let b=allowed.clone();
        let (started, waiting) = mpsc::channel();
        let (done, result) = mpsc::channel();
        let worker=std::thread::spawn(move || { started.send(()).unwrap(); done.send(sentence(&tx, 2, vec![0.; 8], 0, &a, &b)).unwrap(); });
        waiting.recv().unwrap();
        assert!(result.recv_timeout(Duration::from_millis(60)).is_err(), "second sentence must wait for budget");
        alive.store(false, Ordering::Release);
        assert!(!result.recv_timeout(Duration::from_secs(1)).unwrap());
        worker.join().unwrap();
        drop(rx);
    }
    #[test]
    fn oversized_sentence_waits_for_forwarding_and_errors_remain_ordered() {
        let alive=Arc::new(AtomicBool::new(true)); let allowed=Arc::new(AtomicBool::new(true));
        let (tx, rx)=channel(16); let (done, result)=mpsc::channel();
        let a=alive.clone(); let b=allowed.clone();
        let producer=std::thread::spawn(move || { let ok=sentence(&tx, 7, vec![1.; 8], 0, &a, &b); done.send(ok).unwrap(); error(&tx, "failed".into(), &a, &b) });
        assert!(result.recv_timeout(Duration::from_millis(60)).is_err());
        let mut events=Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |id, _| { events.push(id); OutputResult::Complete }, |e| assert_eq!(e, "failed"), |_| panic!("unexpected discard"));
        assert!(result.recv().unwrap()); assert!(producer.join().unwrap()); assert_eq!(events, [7]);
    }
    #[test]
    fn failure_after_begin_discards_only_later_accepted_work() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let (tx, rx) = channel(1024);
        assert!(sentence(&tx, 1, vec![0.1; 8], 8, &alive, &allowed));
        assert!(sentence(&tx, 2, vec![0.2; 8], 8, &alive, &allowed));
        drop(tx);
        let mut discarded = Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |_, _| OutputResult::FailedAfterBegin,
            |_| panic!("unexpected error"), |id| discarded.push(id));
        assert_eq!(discarded, [2]);
        assert!(!allowed.load(Ordering::Acquire));
    }
    #[test]
    fn queued_error_fences_admission_and_discards_later_work() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let (tx, rx) = channel(1024);
        assert!(sentence(&tx, 1, vec![0.1; 8], 8, &alive, &allowed));
        assert!(error(&tx, "synthesis failed".into(), &alive, &allowed));
        assert!(sentence(&tx, 2, vec![0.2; 8], 8, &alive, &allowed));
        let mut played = Vec::new(); let mut discarded = Vec::new(); let mut errors = Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |id, _| { played.push(id); OutputResult::Complete },
            |message| errors.push(message), |id| discarded.push(id));
        assert_eq!(played, [1]);
        assert_eq!(discarded, [2]);
        assert_eq!(errors, ["synthesis failed"]);
        assert!(!allowed.load(Ordering::Acquire));
        assert!(!sentence(&tx, 3, vec![0.3; 8], 8, &alive, &allowed));
    }
    #[cfg(feature = "reader-spooled-prefetch")]
    #[test]
    fn queued_error_releases_spooled_work_after_the_error() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let (tx, rx) = spooled_channel(&std::env::temp_dir(), 64, 64, 1024).unwrap();
        assert!(sentence(&tx, 1, vec![0.1; 8], 8, &alive, &allowed));
        assert!(error(&tx, "synthesis failed".into(), &alive, &allowed));
        assert!(sentence(&tx, 2, vec![0.2; 8], 8, &alive, &allowed));
        let mut discarded = Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |_, _| OutputResult::Complete,
            |message| assert_eq!(message, "synthesis failed"), |id| discarded.push(id));
        assert_eq!(discarded, [2]);
        assert!(!allowed.load(Ordering::Acquire));
        let retry = AtomicBool::new(true);
        assert!(matches!(tx.shared.spool.as_ref().unwrap().try_write(&[0.3; 16], 8, &alive, &retry).unwrap(),
            pcm_spool::TryWrite::Stored(_)), "discarded slots should release their disk budget");
    }
    #[cfg(feature = "reader-spooled-prefetch")]
    #[test]
    fn spooled_stage_accepts_a_chapter_beyond_memory_queue_and_preserves_order() {
        let alive = Arc::new(AtomicBool::new(true)); let allowed = Arc::new(AtomicBool::new(true));
        let (tx, rx) = spooled_channel(&std::env::temp_dir(), 48, 8192, 32 * 1024).unwrap();
        let stats = stats_handle(&rx);
        let (done, received) = mpsc::channel();
        let a = alive.clone(); let b = allowed.clone();
        let producer = std::thread::spawn(move || {
            for index in 0..80u32 {
                if !sentence(&tx, index, vec![index as f32; 8], 16, &a, &b) { return; }
            }
            done.send(()).unwrap();
        });
        let all_queued = received.recv_timeout(Duration::from_secs(2)).is_ok();
        if !all_queued { alive.store(false, Ordering::Release); drop(rx); producer.join().unwrap(); panic!("producer did not queue chapter"); }
        producer.join().unwrap();
        let mut seen = Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |id, pcm| { seen.push((id, pcm[0])); OutputResult::Complete },
            |_| panic!("unexpected error"), |_| panic!("unexpected discard"));
        assert_eq!(seen, (0..80u32).map(|i| (i, i as f32)).collect::<Vec<_>>());
        assert_eq!(stats.snapshot(), SpoolStats { memory: 1, disk: 79, ..SpoolStats::default() });
    }
    #[cfg(feature = "reader-spooled-prefetch")]
    #[test]
    fn corrupt_spooled_audio_stops_before_metadata_and_discards_queued_work() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let (tx, rx) = spooled_channel(&std::env::temp_dir(), 32, 1024, 1024).unwrap();
        let stats = stats_handle(&rx);
        assert!(sentence(&tx, 1, vec![0.1; 8], 8, &alive, &allowed));
        assert!(sentence(&tx, 2, vec![0.2; 8], 8, &alive, &allowed));
        tx.shared.spool.as_ref().unwrap().corrupt_first_sample_for_test();
        drop(tx);
        let mut errors = Vec::new(); let mut discarded = Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |_, _| panic!("invalid audio must not reach output"),
            |error| errors.push(error), |id| discarded.push(id));
        assert_eq!(discarded, [1, 2]);
        assert_eq!(errors.len(), 1);
        assert!(!allowed.load(Ordering::Acquire));
        assert_eq!(stats.snapshot(), SpoolStats { disk: 2, read_errors: 1, ..SpoolStats::default() });
    }
    #[cfg(feature = "reader-spooled-prefetch")]
    #[test]
    fn sentence_larger_than_disk_budget_uses_memory_without_losing_audio() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (tx, rx) = spooled_channel(&std::env::temp_dir(), 32, 16, 1024).unwrap();
        let stats = stats_handle(&rx);
        let producer = {
            let alive = alive.clone();
            let allowed = allowed.clone();
            std::thread::spawn(move || sentence(&tx, 3, vec![0.5; 8], 8, &alive, &allowed))
        };
        let mut received = Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |id, pcm| { received.push((id, pcm.to_vec())); OutputResult::Complete },
            |_| panic!("unexpected error"), |_| panic!("unexpected discard"));
        assert!(producer.join().unwrap());
        assert_eq!(received, [(3, vec![0.5; 8])]);
        assert_eq!(stats.snapshot(), SpoolStats { memory: 1, declined: 1, ..SpoolStats::default() });
    }
    #[cfg(feature = "reader-spooled-prefetch")]
    #[test]
    fn failed_spool_writes_fall_back_to_memory_in_order() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (tx, rx) = spooled_channel(&std::env::temp_dir(), 64, 1024, 1024).unwrap();
        let stats = stats_handle(&rx);
        assert!(sentence(&tx, 1, vec![0.25; 8], 8, &alive, &allowed));
        tx.shared.spool.as_ref().unwrap().fail_writes_for_test();
        let producer = {
            let alive = alive.clone();
            let allowed = allowed.clone();
            std::thread::spawn(move || sentence(&tx, 2, vec![0.5; 8], 8, &alive, &allowed))
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while stats.snapshot().declined == 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(POLL);
        }
        assert_eq!(stats.snapshot().declined, 1);
        let mut received = Vec::new();
        forward(rx, &alive, &allowed, |id| *id, |id, pcm| { received.push((id, pcm.to_vec())); OutputResult::Complete },
            |_| panic!("unexpected error"), |_| panic!("unexpected discard"));
        assert!(producer.join().unwrap());
        assert_eq!(received, [(1, vec![0.25; 8]), (2, vec![0.5; 8])]);
        assert_eq!(stats.snapshot(), SpoolStats { memory: 2, declined: 1, ..SpoolStats::default() });
    }
    #[cfg(feature = "reader-spooled-prefetch")]
    #[test]
    fn cancellation_releases_a_producer_waiting_for_disk_budget() {
        let alive = Arc::new(AtomicBool::new(true)); let allowed = Arc::new(AtomicBool::new(true));
        let (tx, rx) = spooled_channel(&std::env::temp_dir(), 32, 32, 1024).unwrap();
        assert!(sentence(&tx, 1, vec![0.1; 8], 8, &alive, &allowed));
        let a = alive.clone(); let b = allowed.clone(); let (done, received) = mpsc::channel();
        let producer = std::thread::spawn(move || done.send(sentence(&tx, 2, vec![0.2; 8], 8, &a, &b)).unwrap());
        assert!(received.recv_timeout(Duration::from_millis(60)).is_err());
        alive.store(false, Ordering::Release);
        assert!(!received.recv_timeout(Duration::from_secs(1)).unwrap());
        producer.join().unwrap();
        drop(rx);
    }
}
