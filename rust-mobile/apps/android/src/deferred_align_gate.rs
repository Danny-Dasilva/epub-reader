//! Session-local, one-job handoff for the opt-in deferred alignment probe.
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}};

static WORKER_ACTIVE: AtomicBool = AtomicBool::new(false);
pub struct WorkerPermit;
impl WorkerPermit {
    pub fn acquire() -> Option<Self> {
        WORKER_ACTIVE.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).ok().map(|_| Self)
    }
}
impl Drop for WorkerPermit { fn drop(&mut self) { WORKER_ACTIVE.store(false, Ordering::Release); } }

/// A producer can finish before its already-queued PCM finishes presenting.
/// Keep publication valid during that drain, but stop immediately if output
/// fails. Session cancellation is additionally fenced by `alive`.
pub struct OutputLifetime { allowed: Arc<AtomicBool> }
impl Default for OutputLifetime {
    fn default() -> Self { Self { allowed: Arc::new(AtomicBool::new(true)) } }
}
impl OutputLifetime {
    pub fn allowed(&self) -> Arc<AtomicBool> { self.allowed.clone() }
    pub fn queue_closed(&self, output_failed: bool) {
        if output_failed { self.allowed.store(false, Ordering::Release); }
    }
    pub fn drain_finished(&self) { self.allowed.store(false, Ordering::Release); }
}
impl Drop for OutputLifetime { fn drop(&mut self) { self.drain_finished(); } }

const UNREGISTERED: u64 = u64::MAX;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key { pub chapter: usize, pub sentence: usize }
#[derive(Debug)]
pub struct Slot { key: Key, start: AtomicU64 }
impl Slot {
    pub fn start(&self) -> Option<u64> { match self.start.load(Ordering::Acquire) { UNREGISTERED => None, n => Some(n) } }
}
pub struct Gate { slots: Mutex<Vec<Arc<Slot>>>, capacity: usize }
impl Default for Gate {
    fn default() -> Self { Self::with_capacity(1) }
}
impl Gate {
    /// A fixed capacity bounds queued PCM and transcription copies. A job
    /// retains its slot until it completes or registration is revoked.
    pub fn with_capacity(capacity: usize) -> Self {
        assert!((1..=2).contains(&capacity));
        Self { slots: Mutex::new(Vec::with_capacity(capacity)), capacity }
    }
    pub fn reserve(&self, key: Key) -> Option<Arc<Slot>> {
        let mut guard = self.slots.lock().ok()?;
        if guard.len() >= self.capacity || guard.iter().any(|slot| slot.key == key) { return None; }
        let slot = Arc::new(Slot { key, start: AtomicU64::new(UNREGISTERED) });
        guard.push(slot.clone());
        Some(slot)
    }
    /// The PCM Begin carries the original Arc, not merely the source key.
    /// An old Begin can never register a later reservation for the same key.
    pub fn register(&self, token: &Arc<Slot>, key: Key, start: u64) -> bool {
        let Ok(guard) = self.slots.lock() else { return false; };
        let Some(slot) = guard.iter().find(|slot| Arc::ptr_eq(slot, token) && slot.key == key) else { return false; };
        if start == UNREGISTERED { return false; }
        slot.start.compare_exchange(UNREGISTERED, start, Ordering::Release, Ordering::Relaxed).is_ok()
    }
    pub fn release(&self, slot: &Arc<Slot>) {
        if let Ok(mut guard) = self.slots.lock() {
            if let Some(index) = guard.iter().position(|active| Arc::ptr_eq(active, slot)) { guard.remove(index); }
        }
    }
    /// Resolve timeout against registration under the same lock used by Begin.
    /// Exactly one wins: a valid start is returned, or this slot is revoked.
    pub fn resolve_wait(&self, slot: &Arc<Slot>, alive: &AtomicBool, allowed: &AtomicBool) -> Option<u64> {
        let mut guard = self.slots.lock().ok()?;
        let index = guard.iter().position(|active| Arc::ptr_eq(active, slot))?;
        if alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire) {
            if let Some(start) = slot.start() { return Some(start); }
        }
        guard.remove(index);
        None
    }
}

/// A bounded registration wait. Follow with Gate::resolve_wait so a Begin
/// racing the deadline either wins registration or observes revocation.
pub fn wait_for_registration(slot: &Slot, alive: &AtomicBool, allowed: &AtomicBool,
    timeout: std::time::Duration) -> Option<u64> {
    let deadline = std::time::Instant::now().checked_add(timeout);
    while alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire) {
        if let Some(start) = slot.start() {
            return (alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire)).then_some(start);
        }
        let remaining = deadline.and_then(|d| d.checked_duration_since(std::time::Instant::now()))?;
        if remaining.is_zero() { return None; }
        std::thread::sleep(remaining.min(std::time::Duration::from_millis(20)));
    }
    None
}

/// Do not publish audio-relative intervals that are invalid, no longer in the
/// live segment, or have already completed according to the sampled clock.
pub fn future_interval(start: u64, end: u64, segment_start: u64, segment_end: u64, frame: u64) -> Option<(u64,u64)> {
    let start = segment_start.checked_add(start)?;
    let end = segment_start.checked_add(end)?;
    (start < end && end <= segment_end && end > frame).then_some((start,end))
}

/// Read while holding the session timeline lock; the timeline itself belongs
/// to one playback session and is replaced on seek.
pub fn may_publish(alive: &AtomicBool, allowed: &AtomicBool, segment_present: bool) -> bool {
    segment_present && alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire)
}

/// Wait without holding the timeline lock for output to provide a qualified
/// positive sample. Zero can mean either a real initial position or no track.
/// A failed read, cancellation, output failure, or deadline never fabricates
/// a clock value. The caller must sample again immediately before publishing.
pub fn wait_for_clock<F>(alive: &AtomicBool, allowed: &AtomicBool, timeout: std::time::Duration, mut sample: F) -> bool
where F: FnMut() -> Option<u64> {
    let deadline = std::time::Instant::now().checked_add(timeout);
    while alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire) {
        if sample().is_some_and(|frame| frame > 0) {
            return alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire);
        }
        let Some(remaining) = deadline.and_then(|d| d.checked_duration_since(std::time::Instant::now())) else { return false; };
        if remaining.is_zero() { return false; }
        std::thread::sleep(remaining.min(std::time::Duration::from_millis(20)));
    }
    false
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn two_slots_allow_one_running_and_one_queued_without_duplicate_keys() {
        let gate = Gate::with_capacity(2);
        let first = Key { chapter: 0, sentence: 0 };
        let second = Key { chapter: 0, sentence: 1 };
        let a = gate.reserve(first).unwrap();
        assert!(gate.reserve(first).is_none());
        let b = gate.reserve(second).unwrap();
        assert!(gate.reserve(Key { chapter: 0, sentence: 2 }).is_none());
        assert!(gate.register(&b, second, 60));
        assert!(gate.register(&a, first, 0));
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        assert_eq!(gate.resolve_wait(&a, &alive, &allowed), Some(0));
        assert_eq!(gate.resolve_wait(&b, &alive, &allowed), Some(60));
        gate.release(&a);
        assert!(gate.reserve(first).is_some());
        assert_eq!(gate.resolve_wait(&b, &alive, &allowed), Some(60));
    }
    #[test] fn timing_out_one_slot_neither_cancels_nor_registers_the_other() {
        let gate = Gate::with_capacity(2);
        let key = Key { chapter: 1, sentence: 2 };
        let later = Key { chapter: 1, sentence: 3 };
        let old = gate.reserve(key).unwrap();
        let live = gate.reserve(later).unwrap();
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        assert_eq!(gate.resolve_wait(&old, &alive, &allowed), None);
        let replacement = gate.reserve(key).unwrap();
        assert!(!gate.register(&old, key, 100));
        gate.release(&old);
        assert!(gate.register(&replacement, key, 200));
        assert!(gate.register(&live, later, 300));
        assert_eq!(gate.resolve_wait(&replacement, &alive, &allowed), Some(200));
        assert_eq!(gate.resolve_wait(&live, &alive, &allowed), Some(300));
    }
    #[test] fn cancellation_revokes_only_the_matching_reservation() {
        let gate = Gate::with_capacity(2);
        let a = gate.reserve(Key { chapter: 0, sentence: 1 }).unwrap();
        let b = gate.reserve(Key { chapter: 0, sentence: 2 }).unwrap();
        assert!(gate.register(&a, a.key, 0));
        assert!(gate.register(&b, b.key, 40));
        assert_eq!(gate.resolve_wait(&a, &AtomicBool::new(false), &AtomicBool::new(true)), None);
        assert!(!gate.register(&a, a.key, 1));
        assert_eq!(gate.resolve_wait(&b, &AtomicBool::new(true), &AtomicBool::new(true)), Some(40));
    }
    #[test] fn delayed_qualified_clock_is_not_permanently_discarded() {
        use std::{sync::atomic::AtomicUsize, time::Duration};
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let samples = AtomicUsize::new(0);
        // Old code's one-shot filter turned the first zero into None and
        // permanently discarded an otherwise valid future word.
        let old = Some(0u64).filter(|frame| *frame > 0);
        assert_eq!(old.and_then(|frame| future_interval(10, 20, 0, 30, frame)), None);
        let ready = wait_for_clock(&alive, &allowed, Duration::from_secs(1), || {
            match samples.fetch_add(1, Ordering::Relaxed) { 0 => Some(0), 1 => None, _ => Some(5) }
        });
        assert!(ready);
        // Production re-samples after waiting; evaluate only future words.
        assert_eq!(future_interval(10, 20, 0, 30, 5), Some((10, 20)));
        assert_eq!(future_interval(10, 20, 0, 30, 20), None);
    }
    #[test] fn clock_wait_is_bounded_and_cancellation_fenced() {
        use std::time::Duration;
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        assert!(!wait_for_clock(&alive, &allowed, Duration::ZERO, || Some(0)));
        assert!(!wait_for_clock(&alive, &allowed, Duration::ZERO, || None));
        assert!(!wait_for_clock(&alive, &allowed, Duration::from_secs(1), || {
            alive.store(false, Ordering::Release); None
        }));
        assert!(!may_publish(&alive, &allowed, true));
        alive.store(true, Ordering::Release);
        assert!(!wait_for_clock(&alive, &allowed, Duration::from_secs(1), || {
            alive.store(false, Ordering::Release); Some(4)
        }));
        alive.store(true, Ordering::Release);
        assert!(!wait_for_clock(&alive, &allowed, Duration::from_secs(1), || {
            allowed.store(false, Ordering::Release); None
        }));
        assert!(!may_publish(&alive, &allowed, true));
    }
    #[test] fn one_active_job_and_matching_registration() {
        let gate = Gate::default(); let key = Key { chapter: 1, sentence: 2 };
        let slot = gate.reserve(key).unwrap(); assert!(gate.reserve(key).is_none());
        assert!(!gate.register(&slot, Key { chapter: 1, sentence: 3 }, 12)); assert_eq!(slot.start(), None);
        assert!(gate.register(&slot, key, 23)); assert!(!gate.register(&slot, key, 24)); assert_eq!(slot.start(), Some(23));
        gate.release(&slot); assert!(gate.reserve(key).is_some());
    }
    #[test] fn stale_release_does_not_remove_replacement() {
        let gate = Gate::default(); let key = Key { chapter: 0, sentence: 0 };
        let old = gate.reserve(key).unwrap(); gate.release(&old); let new = gate.reserve(key).unwrap();
        gate.release(&old); assert!(gate.reserve(key).is_none()); assert!(!gate.register(&old, key, 1));
        assert!(gate.register(&new, key, 2)); assert_eq!(new.start(), Some(2));
    }
    #[test] fn timeout_revokes_exact_token_and_rejects_late_same_key_begin() {
        use std::time::Duration;
        let gate = Gate::default(); let key = Key { chapter: 3, sentence: 7 };
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let old = gate.reserve(key).unwrap();
        assert_eq!(wait_for_registration(&old, &alive, &allowed, Duration::ZERO), None);
        assert_eq!(gate.resolve_wait(&old, &alive, &allowed), None);
        let new = gate.reserve(key).unwrap();
        assert!(!gate.register(&old, key, 10));
        assert_eq!(new.start(), None);
        assert!(gate.register(&new, key, 20));
        assert_eq!(gate.resolve_wait(&new, &alive, &allowed), Some(20));
        gate.release(&old);
        assert!(gate.reserve(key).is_none());
    }
    #[test] fn timeout_race_has_exactly_one_winner() {
        use std::sync::Barrier;
        for _ in 0..100 {
            let gate = Arc::new(Gate::default()); let key = Key { chapter: 0, sentence: 0 };
            let slot = gate.reserve(key).unwrap();
            let barrier = Arc::new(Barrier::new(2));
            let other_gate = gate.clone(); let other_slot = slot.clone(); let other_barrier = barrier.clone();
            let begin = std::thread::spawn(move || {
                other_barrier.wait(); other_gate.register(&other_slot, key, 11)
            });
            barrier.wait();
            let result = gate.resolve_wait(&slot, &AtomicBool::new(true), &AtomicBool::new(true));
            let accepted = begin.join().unwrap();
            assert_eq!(accepted, result == Some(11));
            gate.release(&slot);
            let replacement = gate.reserve(key).unwrap();
            assert!(!gate.register(&slot, key, 12));
            assert_eq!(replacement.start(), None);
        }
    }
    #[test] fn cancellation_revokes_even_an_already_registered_token() {
        use std::time::Duration;
        let gate = Gate::default(); let key = Key { chapter: 0, sentence: 0 };
        let slot = gate.reserve(key).unwrap(); let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        assert!(gate.register(&slot, key, 4));
        assert_eq!(wait_for_registration(&slot, &alive, &allowed, Duration::ZERO), Some(4));
        alive.store(false, Ordering::Release);
        assert_eq!(gate.resolve_wait(&slot, &alive, &allowed), None);
        assert!(!gate.register(&slot, key, 5));
        assert!(!may_publish(&alive, &allowed, true));
        assert!(gate.reserve(key).is_some());
    }
    #[test] fn rejects_past_invalid_and_outside_segment() {
        assert_eq!(future_interval(10,20,100,150,119),Some((110,120)));
        assert_eq!(future_interval(10,20,100,150,120),None);
        assert_eq!(future_interval(10,60,100,150,110),None);
        assert_eq!(future_interval(20,10,100,150,110),None);
        assert_eq!(future_interval(1,2,u64::MAX, u64::MAX,0),None);
    }
    #[test] fn cancellation_releases_playback_without_joining_a_busy_worker() {
        use std::{sync::{mpsc, atomic::AtomicBool}, time::Duration};
        let permit = WorkerPermit::acquire().unwrap();
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (entered, entered_rx) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        let (result, result_rx) = mpsc::channel();
        let a = alive.clone(); let b = allowed.clone();
        let worker = std::thread::spawn(move || {
            let _permit = permit; entered.send(()).unwrap();
            release_rx.recv().unwrap(); // stand-in for a nonpreemptible model call
            result.send(may_publish(&a, &b, true)).unwrap();
        });
        entered_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        // The output side is independent of the unfinished alignment call.
        let (pcm_tx, pcm_rx) = mpsc::sync_channel(1);
        pcm_tx.try_send(vec![0.25f32; 8]).unwrap();
        assert_eq!(pcm_rx.recv_timeout(Duration::from_secs(1)).unwrap().len(), 8);
        assert!(result_rx.try_recv().is_err());
        alive.store(false, Ordering::Release);
        assert!(WorkerPermit::acquire().is_none()); // next session skips rather than waiting
        assert!(result_rx.try_recv().is_err()); // playback does not wait for worker
        release.send(()).unwrap();
        assert!(!result_rx.recv_timeout(Duration::from_secs(1)).unwrap());
        worker.join().unwrap();
        assert!(WorkerPermit::acquire().is_some());
    }
    #[test] fn removed_segment_and_output_failure_reject_late_results() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        assert!(!may_publish(&alive, &allowed, false)); // pruned after playback passed it
        allowed.store(false, Ordering::Release);
        assert!(!may_publish(&alive, &allowed, true));
    }
    #[test] fn normal_queue_completion_keeps_publishing_during_drain_only() {
        let alive = AtomicBool::new(true);
        let lifetime = OutputLifetime::default();
        let allowed = lifetime.allowed();
        lifetime.queue_closed(false);
        assert!(may_publish(&alive, &allowed, true));
        lifetime.drain_finished();
        assert!(!may_publish(&alive, &allowed, true));
    }
    #[test] fn failed_output_cancelled_session_and_dropped_owner_reject_results() {
        let alive = AtomicBool::new(true);
        let lifetime = OutputLifetime::default();
        let allowed = lifetime.allowed();
        lifetime.queue_closed(true);
        assert!(!may_publish(&alive, &allowed, true));
        let replacement = OutputLifetime::default();
        let replacement_allowed = replacement.allowed();
        // A still-running old worker cannot publish into a replacement even
        // while the replacement's own output is active.
        assert!(!may_publish(&alive, &allowed, true));
        assert!(may_publish(&alive, &replacement_allowed, true));
        alive.store(false, Ordering::Release);
        assert!(!may_publish(&alive, &replacement_allowed, true));
        drop(replacement);
        assert!(!replacement_allowed.load(Ordering::Acquire));
    }
    #[test] fn worker_completing_after_queue_close_can_publish_before_drain_finishes() {
        use std::{sync::mpsc, time::Duration};
        let lifetime = OutputLifetime::default();
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = lifetime.allowed();
        let (continue_tx, continue_rx) = mpsc::channel();
        let (result_tx, result_rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            continue_rx.recv_timeout(Duration::from_secs(1)).unwrap();
            result_tx.send(may_publish(&alive, &allowed, true)).unwrap();
        });
        lifetime.queue_closed(false);
        continue_tx.send(()).unwrap();
        assert!(result_rx.recv_timeout(Duration::from_secs(1)).unwrap());
        lifetime.drain_finished();
        worker.join().unwrap();
    }
}
