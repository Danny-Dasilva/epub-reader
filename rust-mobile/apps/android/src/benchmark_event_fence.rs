//! Keep delayed benchmark worker events attached to their originating run.
use std::collections::HashSet;

pub struct EventFence {
    id: String,
    emitted: HashSet<String>,
}

impl EventFence {
    pub fn new(id: String) -> Self { Self { id, emitted: HashSet::new() } }
    pub fn id(&self) -> &str { &self.id }

    /// `None` is reserved for synchronous callers in the current run.
    /// A mismatched worker never consumes the new run's event slot.
    pub fn claim(&mut self, origin: Option<&str>, event: &str) -> Option<bool> {
        if origin.is_some_and(|origin| origin != self.id) { return None; }
        Some(self.emitted.insert(event.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::EventFence;

    #[test]
    fn old_worker_cannot_claim_new_runs_event_or_trace_slot() {
        let mut old = EventFence::new("old".into());
        assert_eq!(old.claim(Some("old"), "synthesis_start"), Some(true));
        let mut current = EventFence::new("new".into());
        assert_eq!(current.claim(Some("old"), "synthesis_complete"), None);
        assert_eq!(current.claim(Some("new"), "synthesis_complete"), Some(true));
        assert_eq!(current.claim(Some("new"), "synthesis_complete"), Some(false));
    }

    #[test]
    fn synchronous_events_and_same_run_repetitions_keep_existing_semantics() {
        let mut run = EventFence::new("id".into());
        assert_eq!(run.id(), "id");
        assert_eq!(run.claim(None, "reader_ready"), Some(true));
        assert_eq!(run.claim(None, "reader_ready"), Some(false));
        assert_eq!(run.claim(Some("id"), "model_ready"), Some(true));
    }
}
