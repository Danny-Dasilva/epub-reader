//! Identify long preparation that would delay Play for multiple chunks.
use std::sync::{Arc, Mutex};

struct Ticket {
    sentence: usize,
    prefer_streaming: bool,
}

#[derive(Default)]
struct State {
    epoch: u64,
    current: Option<Ticket>,
}

#[derive(Default)]
pub struct LongPreparation(Mutex<State>);

pub struct Guard { phase: Arc<LongPreparation>, epoch: u64 }

impl LongPreparation {
    /// The worker owns only one ticket at a time. Epochs also fence a stale
    /// guard if this invariant changes or a guard is dropped after replacement.
    pub fn begin(self: &Arc<Self>, sentence: usize) -> Option<Guard> {
        let mut state = self.0.lock().ok()?;
        state.epoch = state.epoch.wrapping_add(1);
        state.current = Some(Ticket { sentence, prefer_streaming: false });
        Some(Guard { phase: self.clone(), epoch: state.epoch })
    }

    /// Return false if the state cannot be inspected. A false result preserves
    /// the existing wait behavior rather than discarding unknown work.
    pub fn should_stream(&self, sentence: usize) -> bool {
        self.0.try_lock().ok().is_some_and(|state| state.current.as_ref()
            .is_some_and(|ticket| ticket.sentence == sentence && ticket.prefer_streaming))
    }
}

impl Guard {
    /// Prefer streaming until the preloader reaches the final chunk.
    pub fn set_prefer_streaming(&self, prefer_streaming: bool) {
        if let Ok(mut state) = self.phase.0.lock() {
            if state.epoch == self.epoch {
                if let Some(ticket) = state.current.as_mut() { ticket.prefer_streaming = prefer_streaming; }
            }
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if let Ok(mut state) = self.phase.0.lock() {
            if state.epoch == self.epoch { state.current = None; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streams_matching_long_work_until_the_final_chunk() {
        let phase = Arc::new(LongPreparation::default());
        let guard = phase.begin(4).unwrap();
        assert!(!phase.should_stream(4));
        guard.set_prefer_streaming(true);
        assert!(phase.should_stream(4));
        assert!(!phase.should_stream(3));
        guard.set_prefer_streaming(false);
        assert!(!phase.should_stream(4));
        drop(guard);
        assert!(!phase.should_stream(4));
    }
    #[test]
    fn replacement_and_stale_guard_do_not_publish_or_clear_new_work() {
        let phase = Arc::new(LongPreparation::default());
        let old = phase.begin(3).unwrap();
        let new = phase.begin(3).unwrap();
        old.set_prefer_streaming(true);
        assert!(!phase.should_stream(3));
        new.set_prefer_streaming(true);
        old.set_prefer_streaming(false);
        drop(old);
        assert!(phase.should_stream(3));
        drop(new);
        assert!(!phase.should_stream(3));
    }
    #[test]
    fn contended_or_poisoned_state_preserves_existing_wait_policy() {
        let phase = Arc::new(LongPreparation::default());
        let guard = phase.begin(0).unwrap();
        guard.set_prefer_streaming(true);
        let locked = phase.0.lock().unwrap();
        assert!(!phase.should_stream(0));
        drop(locked);
        let other = phase.clone();
        let _ = std::thread::spawn(move || { let _lock = other.0.lock().unwrap(); panic!("synthetic"); }).join();
        assert!(!phase.should_stream(0));
    }
}
