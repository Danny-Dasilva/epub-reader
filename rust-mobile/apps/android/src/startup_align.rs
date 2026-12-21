//! Bounded first-sentence pre-roll for the experimental Phonon pipeline.
use std::sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Published, Unavailable, TimedOut, Cancelled }
enum State<T> { Unarmed, Waiting(Arc<T>), Finished(Outcome) }
pub struct Gate<T> { state: Mutex<State<T>>, wake: Condvar }
impl<T> Default for Gate<T> {
    fn default() -> Self { Self { state: Mutex::new(State::Unarmed), wake: Condvar::new() } }
}
impl<T> Gate<T> {
    pub fn is_waiting(&self, token: &Arc<T>) -> bool {
        self.state.lock().is_ok_and(|state| matches!(&*state, State::Waiting(current) if Arc::ptr_eq(current, token)))
    }
    pub fn arm(&self, token: Arc<T>) {
        if let Ok(mut state) = self.state.lock() {
            if matches!(*state, State::Unarmed) { *state = State::Waiting(token); }
        }
    }
    pub fn unavailable(&self) {
        if let Ok(mut state) = self.state.lock() {
            if !matches!(*state, State::Finished(_)) { *state = State::Finished(Outcome::Unavailable); }
            self.wake.notify_all();
        }
    }
    /// Linearize publication against timeout. `publish` must be a short,
    /// nonblocking mutation; acquire any timeline lock before calling this.
    /// None means this token lost the race and should use the normal late path.
    pub fn complete(&self, token: &Arc<T>, publish: impl FnOnce() -> bool) -> Option<Outcome> {
        let mut state = self.state.lock().ok()?;
        if !matches!(&*state, State::Waiting(current) if Arc::ptr_eq(current, token)) { return None; }
        let outcome = if publish() { Outcome::Published } else { Outcome::Unavailable };
        *state = State::Finished(outcome);
        self.wake.notify_all();
        Some(outcome)
    }
    /// Deadline counts wall time including pauses. Cancellation is checked at
    /// least every 20ms while the thread is scheduled; no timeline lock held.
    pub fn wait(&self, alive: &AtomicBool, allowed: &AtomicBool, timeout: Duration) -> Outcome {
        let deadline = Instant::now().checked_add(timeout);
        let Ok(mut state) = self.state.lock() else { return Outcome::Unavailable; };
        loop {
            if !alive.load(Ordering::Acquire) || !allowed.load(Ordering::Acquire) {
                *state = State::Finished(Outcome::Cancelled);
                self.wake.notify_all();
                return Outcome::Cancelled;
            }
            match &*state {
                State::Finished(outcome) => return *outcome,
                State::Unarmed => return Outcome::Unavailable,
                State::Waiting(_) => {}
            }
            let Some(remaining) = deadline.and_then(|end| end.checked_duration_since(Instant::now())) else {
                *state = State::Finished(Outcome::TimedOut);
                return Outcome::TimedOut;
            };
            if remaining.is_zero() { *state = State::Finished(Outcome::TimedOut); return Outcome::TimedOut; }
            let Ok((next, _)) = self.wake.wait_timeout(state, remaining.min(Duration::from_millis(20))) else { return Outcome::Unavailable; };
            state = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn published_before_start_and_unavailable_are_distinct() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let gate = Gate::default(); let token = Arc::new(()); gate.arm(token.clone());
        assert_eq!(gate.complete(&token, || true), Some(Outcome::Published));
        assert_eq!(gate.wait(&alive, &allowed, Duration::ZERO), Outcome::Published);
        let gate = Gate::default(); let token = Arc::new(()); gate.arm(token.clone());
        assert_eq!(gate.complete(&token, || false), Some(Outcome::Unavailable));
        assert_eq!(gate.wait(&alive, &allowed, Duration::ZERO), Outcome::Unavailable);
    }
    #[test] fn timeout_and_cancel_fence_late_publication() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let gate = Gate::default(); let token = Arc::new(()); gate.arm(token.clone());
        assert_eq!(gate.wait(&alive, &allowed, Duration::ZERO), Outcome::TimedOut);
        assert_eq!(gate.complete(&token, || panic!("late publication")), None);
        let gate = Gate::default(); gate.arm(token.clone()); alive.store(false, Ordering::Release);
        assert_eq!(gate.wait(&alive, &allowed, Duration::from_secs(1)), Outcome::Cancelled);
        assert_eq!(gate.complete(&token, || panic!("cancelled publication")), None);
    }
    #[test] fn only_original_reservation_can_complete() {
        let gate = Gate::default(); let token = Arc::new(()); let old = Arc::new(()); gate.arm(token.clone());
        assert_eq!(gate.complete(&old, || panic!("wrong token")), None);
        assert_eq!(gate.complete(&token, || true), Some(Outcome::Published));
    }
    #[test] fn failure_and_unarmed_do_not_wait() {
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let gate: Gate<()> = Gate::default();
        assert_eq!(gate.wait(&alive, &allowed, Duration::from_secs(60)), Outcome::Unavailable);
        gate.arm(Arc::new(())); gate.unavailable();
        assert_eq!(gate.wait(&alive, &allowed, Duration::from_secs(60)), Outcome::Unavailable);
    }
    #[test] fn cancellation_during_wait_unblocks_without_running_publication() {
        let gate = Arc::new(Gate::default()); let token = Arc::new(()); gate.arm(token.clone());
        let alive = Arc::new(AtomicBool::new(true)); let allowed = Arc::new(AtomicBool::new(true));
        let (g, a, b) = (gate.clone(), alive.clone(), allowed.clone());
        let waiting = std::thread::spawn(move || g.wait(&a, &b, Duration::from_secs(60)));
        alive.store(false, Ordering::Release);
        assert_eq!(waiting.join().unwrap(), Outcome::Cancelled);
        assert_eq!(gate.complete(&token, || panic!("stale result")), None);
    }
    #[test] fn timeout_and_completion_have_only_one_winner() {
        for _ in 0..100 {
            let gate = Arc::new(Gate::default()); let token = Arc::new(()); gate.arm(token.clone());
            let g = gate.clone(); let t = token.clone();
            let finish = std::thread::spawn(move || g.complete(&t, || true));
            let result = gate.wait(&AtomicBool::new(true), &AtomicBool::new(true), Duration::ZERO);
            let completed = finish.join().unwrap();
            match result {
                Outcome::Published => assert_eq!(completed, Some(Outcome::Published)),
                Outcome::TimedOut => assert_eq!(completed, None),
                _ => panic!("unexpected outcome: {result:?}"),
            }
        }
    }
}
