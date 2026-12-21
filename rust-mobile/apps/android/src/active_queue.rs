//! Per-job cancellation broadcasts and service Stop generation fencing.
use std::{collections::HashMap, sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}}};

pub struct ActiveJob {
    pub alive: Arc<AtomicBool>,
    // The registry owns the sole sender; receivers may be cloned freely.
    signal: Option<flume::Sender<()>>,
    cancel_synthesis: Option<Box<dyn FnOnce() + Send>>,
}

impl ActiveJob {
    pub fn new(alive: Arc<AtomicBool>, signal: flume::Sender<()>) -> Self {
        Self { alive, signal: Some(signal), cancel_synthesis: None }
    }

    /// The caller holds the job registry lock, serializing this with Stop and seek.
    pub fn register_synthesis_cancel(&mut self, cancel: impl FnOnce() + Send + 'static) -> bool {
        if !self.alive.load(Ordering::Acquire) { return false; }
        self.cancel_synthesis = Some(Box::new(cancel));
        true
    }

    pub fn clear_synthesis_cancel(&mut self) {
        self.cancel_synthesis = None;
    }

    fn cancel(&mut self) {
        self.alive.store(false, Ordering::Release);
        self.signal.take();
        if let Some(cancel) = self.cancel_synthesis.take() { cancel(); }
    }
}

pub fn signal_cancelled(jobs: &mut HashMap<u64, ActiveJob>) {
    for job in jobs.values_mut() {
        if !job.alive.load(Ordering::Acquire) { job.cancel(); }
    }
}

/// Register under the same mutex used by `cancel_all`. A Stop that occurred
/// since the UI captured `expected` must cancel a job even if it had not yet
/// reached the registry; the owned signal is dropped on rejection.
pub fn register_if_current(
    jobs: &mut HashMap<u64, ActiveJob>, generation: &AtomicU64, expected: u64,
    id: u64, alive: Arc<AtomicBool>, signal: flume::Sender<()>,
) -> bool {
    if generation.load(Ordering::Acquire) != expected || !alive.load(Ordering::Acquire) {
        alive.store(false, Ordering::Release);
        return false;
    }
    jobs.insert(id, ActiveJob::new(alive, signal));
    true
}

/// Caller holds the registry mutex. Advancing the generation inside the same
/// critical section fences both registered jobs and later stale registrations.
pub fn cancel_all(jobs: &mut HashMap<u64, ActiveJob>, generation: &AtomicU64) {
    generation.fetch_add(1, Ordering::AcqRel);
    for job in jobs.values_mut() {
        job.cancel();
    }
}

/// Teardown cancels only jobs accepted by that particular service instance.
pub fn cancel_job(jobs: &mut HashMap<u64, ActiveJob>, id: u64) {
    if let Some(job) = jobs.get_mut(&id) {
        job.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_wakes_only_cancelled_epoch_and_preserves_replacement() {
        let old = Arc::new(AtomicBool::new(true));
        let new = Arc::new(AtomicBool::new(true));
        let (old_signal, old_cancelled) = flume::bounded::<()>(0);
        let (new_signal, new_cancelled) = flume::bounded::<()>(0);
        let mut jobs = HashMap::from([
            (1, ActiveJob::new(old.clone(), old_signal)),
            (2, ActiveJob::new(new.clone(), new_signal)),
        ]);
        old.store(false, Ordering::Release);
        signal_cancelled(&mut jobs);
        assert!(matches!(old_cancelled.try_recv(), Err(flume::TryRecvError::Disconnected)));
        assert!(matches!(new_cancelled.try_recv(), Err(flume::TryRecvError::Empty)));
        assert!(new.load(Ordering::Acquire));
    }

    #[test]
    fn cancellation_terminates_only_the_registered_synthesis() {
        let old = Arc::new(AtomicBool::new(true));
        let replacement = Arc::new(AtomicBool::new(true));
        let terminated = Arc::new(AtomicU64::new(0));
        let (old_signal, _) = flume::bounded::<()>(0);
        let (new_signal, _) = flume::bounded::<()>(0);
        let mut old_job = ActiveJob::new(old.clone(), old_signal);
        let mut new_job = ActiveJob::new(replacement, new_signal);
        assert!(old_job.register_synthesis_cancel(|| panic!("completed synthesis was terminated")));
        old_job.clear_synthesis_cancel();
        let old_termination = terminated.clone();
        assert!(old_job.register_synthesis_cancel(move || {
            old_termination.fetch_add(1, Ordering::Relaxed);
        }));
        assert!(new_job.register_synthesis_cancel(|| panic!("replacement synthesis was terminated")));
        let mut jobs = HashMap::from([(1, old_job), (2, new_job)]);
        old.store(false, Ordering::Release);
        signal_cancelled(&mut jobs);
        signal_cancelled(&mut jobs);
        assert_eq!(terminated.load(Ordering::Relaxed), 1);
        assert!(!jobs.get_mut(&1).unwrap().register_synthesis_cancel(|| panic!("stale synthesis was registered")));
    }

    #[test]
    fn service_stop_wakes_all_registered_jobs() {
        let a = Arc::new(AtomicBool::new(true));
        let b = Arc::new(AtomicBool::new(true));
        let (sa, ra) = flume::bounded::<()>(0);
        let (sb, rb) = flume::bounded::<()>(0);
        let mut jobs = HashMap::from([(1, ActiveJob::new(a.clone(), sa)), (2, ActiveJob::new(b.clone(), sb))]);
        let generation = AtomicU64::new(0);
        cancel_all(&mut jobs, &generation);
        assert!(!a.load(Ordering::Acquire) && !b.load(Ordering::Acquire));
        assert!(matches!(ra.try_recv(), Err(flume::TryRecvError::Disconnected)));
        assert!(matches!(rb.try_recv(), Err(flume::TryRecvError::Disconnected)));
    }

    #[test]
    fn stop_before_registration_rejects_only_the_stale_job() {
        let generation = AtomicU64::new(0);
        let expected = generation.load(Ordering::Acquire);
        let old = Arc::new(AtomicBool::new(true));
        let (old_signal, old_cancelled) = flume::bounded::<()>(0);
        let mut jobs = HashMap::new();
        // Previously this Stop saw an empty ACTIVE map and the later insert
        // remained live, allowing an earlier Play request to start afterward.
        cancel_all(&mut jobs, &generation);
        assert!(!register_if_current(&mut jobs, &generation, expected, 1, old.clone(), old_signal));
        assert!(!old.load(Ordering::Acquire));
        assert!(matches!(old_cancelled.try_recv(), Err(flume::TryRecvError::Disconnected)));
        let new = Arc::new(AtomicBool::new(true));
        let (new_signal, new_cancelled) = flume::bounded::<()>(0);
        let fresh = generation.load(Ordering::Acquire);
        assert!(register_if_current(&mut jobs, &generation, fresh, 2, new.clone(), new_signal));
        assert!(new.load(Ordering::Acquire));
        assert!(matches!(new_cancelled.try_recv(), Err(flume::TryRecvError::Empty)));
    }

    #[test]
    fn stop_after_registration_wakes_that_job() {
        let generation = AtomicU64::new(0);
        let alive = Arc::new(AtomicBool::new(true));
        let (signal, cancelled) = flume::bounded::<()>(0);
        let mut jobs = HashMap::new();
        assert!(register_if_current(&mut jobs, &generation, 0, 1, alive.clone(), signal));
        cancel_all(&mut jobs, &generation);
        assert!(!alive.load(Ordering::Acquire));
        assert!(matches!(cancelled.try_recv(), Err(flume::TryRecvError::Disconnected)));
    }

    #[test]
    fn stop_between_play_and_registration_fences_concurrent_start() {
        use std::sync::{Mutex, mpsc};
        use std::time::Duration;
        let jobs = Arc::new(Mutex::new(HashMap::new()));
        let generation = Arc::new(AtomicU64::new(0));
        let alive = Arc::new(AtomicBool::new(true));
        let (signal, cancelled) = flume::bounded::<()>(0);
        let (ready_tx, ready_rx) = mpsc::channel();
        let (continue_tx, continue_rx) = mpsc::channel();
        let worker = {
            let jobs = jobs.clone(); let generation = generation.clone(); let alive = alive.clone();
            std::thread::spawn(move || {
                let captured = generation.load(Ordering::Acquire);
                ready_tx.send(()).unwrap();
                continue_rx.recv_timeout(Duration::from_secs(2)).unwrap();
                register_if_current(&mut jobs.lock().unwrap(), &generation, captured, 1, alive, signal)
            })
        };
        ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        // This is the previously missed interleaving: the Play worker exists,
        // but has not yet inserted its job into ACTIVE when Stop scans it.
        cancel_all(&mut jobs.lock().unwrap(), &generation);
        continue_tx.send(()).unwrap();
        assert!(!worker.join().unwrap());
        assert!(!alive.load(Ordering::Acquire));
        assert!(jobs.lock().unwrap().is_empty());
        assert!(matches!(cancelled.try_recv(), Err(flume::TryRecvError::Disconnected)));
    }

    #[test]
    fn old_worker_cleanup_after_service_stop_keeps_fresh_play_live() {
        let generation = AtomicU64::new(0);
        let mut jobs = HashMap::new();
        let old = Arc::new(AtomicBool::new(true));
        let (old_signal, old_cancelled) = flume::bounded::<()>(0);
        assert!(register_if_current(&mut jobs, &generation, 0, 11, old.clone(), old_signal));
        // Explicit Media3 Stop fences earlier Play requests.
        cancel_all(&mut jobs, &generation);
        assert!(!old.load(Ordering::Acquire));
        assert!(matches!(old_cancelled.try_recv(), Err(flume::TryRecvError::Disconnected)));
        let new = Arc::new(AtomicBool::new(true));
        let (new_signal, new_cancelled) = flume::bounded::<()>(0);
        let captured = generation.load(Ordering::Acquire);
        assert!(register_if_current(&mut jobs, &generation, captured, 12, new.clone(), new_signal));
        // nativeRun's delayed completion removes only its unique old job ID.
        jobs.remove(&11);
        assert!(new.load(Ordering::Acquire));
        assert!(matches!(new_cancelled.try_recv(), Err(flume::TryRecvError::Empty)));
        assert!(jobs.contains_key(&12));
    }

    #[test]
    fn old_service_teardown_preserves_pending_and_registered_replacements() {
        let generation = AtomicU64::new(0);
        let mut jobs = HashMap::new();
        let old = Arc::new(AtomicBool::new(true));
        let (old_signal, old_cancelled) = flume::bounded::<()>(0);
        assert!(register_if_current(&mut jobs, &generation, 0, 1, old.clone(), old_signal));
        let pending_generation = generation.load(Ordering::Acquire);
        let replacement = Arc::new(AtomicBool::new(true));
        let (replacement_signal, replacement_cancelled) = flume::bounded::<()>(0);
        assert!(register_if_current(&mut jobs, &generation, 0, 2, replacement.clone(), replacement_signal));
        cancel_job(&mut jobs, 1);
        assert!(!old.load(Ordering::Acquire));
        assert!(matches!(old_cancelled.try_recv(), Err(flume::TryRecvError::Disconnected)));
        assert!(replacement.load(Ordering::Acquire));
        assert!(matches!(replacement_cancelled.try_recv(), Err(flume::TryRecvError::Empty)));
        let pending = Arc::new(AtomicBool::new(true));
        let (signal, cancelled) = flume::bounded::<()>(0);
        assert!(register_if_current(&mut jobs, &generation, pending_generation, 3, pending.clone(), signal));
        assert!(pending.load(Ordering::Acquire));
        assert!(matches!(cancelled.try_recv(), Err(flume::TryRecvError::Empty)));
    }

    #[test]
    fn removal_after_pre_registration_cancel_closes_signal() {
        let alive = Arc::new(AtomicBool::new(false));
        let (signal, receiver) = flume::bounded::<()>(0);
        let mut jobs = HashMap::new();
        jobs.insert(3, ActiveJob::new(alive.clone(), signal));
        // Mirrors play()'s mandatory check immediately after registration.
        if !alive.load(Ordering::Acquire) { jobs.remove(&3); }
        assert!(matches!(receiver.try_recv(), Err(flume::TryRecvError::Disconnected)));
    }
}
