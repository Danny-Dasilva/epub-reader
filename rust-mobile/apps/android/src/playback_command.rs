//! Reconcile delayed audio samples with asynchronous UI play/pause commands.
use std::sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}};
use std::time::{Duration, Instant};

// If Android loses the posted service callback, do not leave the UI frozen.
const ACK_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct PlaybackCommand {
    revision: Arc<AtomicU64>,
    pending_live: Arc<AtomicBool>,
    pending: Option<(u64, Instant)>,
}

impl PlaybackCommand {
    pub fn handle(&self) -> Arc<AtomicU64> { self.revision.clone() }
    pub fn pending_handle(&self) -> Arc<AtomicBool> { self.pending_live.clone() }

    pub fn request(&mut self, id: u64, now: Instant) {
        self.revision.fetch_add(1, Ordering::AcqRel);
        self.pending = Some((id, now));
        self.pending_live.store(true, Ordering::Release);
    }


    pub fn reset(&mut self) {
        self.revision.fetch_add(1, Ordering::AcqRel);
        self.pending = None;
        self.pending_live.store(false, Ordering::Release);
    }

    /// Samples before the latest tap, or before Android processes that tap,
    /// must not overwrite the UI's optimistic playback state. An acknowledged
    /// failed resume is still applied: the observed paused state is authoritative.
    pub fn accepts(&mut self, revision: u64, acknowledged: Option<u64>, now: Instant) -> bool {
        if revision != self.revision.load(Ordering::Acquire) { return false; }
        if let Some((id, started)) = self.pending {
            if acknowledged.is_none_or(|ack| ack < id)
                && now.saturating_duration_since(started) < ACK_TIMEOUT
            { return false; }
            self.pending = None;
            self.pending_live.store(false, Ordering::Release);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_old_sample_and_waits_for_latest_of_rapid_reversals() {
        let mut state = PlaybackCommand::default();
        let now = Instant::now();
        let handle = state.handle();
        let pending = state.pending_handle();
        assert!(!pending.load(Ordering::Acquire));
        let before = handle.load(Ordering::Acquire);
        state.request(1, now); // pause
        state.request(2, now); // resume
        assert!(pending.load(Ordering::Acquire));
        let current = handle.load(Ordering::Acquire);
        assert!(!state.accepts(before, Some(2), now));
        assert!(!state.accepts(current, Some(0), now));
        assert!(!state.accepts(current, Some(1), now));
        assert!(state.accepts(current, Some(2), now));
        assert!(!pending.load(Ordering::Acquire));
        // Once acknowledged, subsequent external focus changes are observed.
        assert!(state.accepts(current, Some(2), now));
    }

    #[test]
    fn rejected_resume_and_lost_callback_do_not_freeze_state() {
        let mut state = PlaybackCommand::default();
        let now = Instant::now();
        state.request(7, now);
        let revision = state.handle().load(Ordering::Acquire);
        // Acknowledgement only means the service processed the request, not
        // that audio focus or playback succeeded; the caller applies reality.
        assert!(state.accepts(revision, Some(7), now));
        state.request(8, now);
        let revision = state.handle().load(Ordering::Acquire);
        assert!(!state.accepts(revision, None, now));
        assert!(state.accepts(revision, None, now + ACK_TIMEOUT));
    }

    #[test]
    fn new_session_rejects_old_samples() {
        let mut state = PlaybackCommand::default();
        let old = state.handle().load(Ordering::Acquire);
        state.request(1, Instant::now());
        state.reset();
        assert!(!state.accepts(old, Some(1), Instant::now()));
        assert!(state.accepts(state.handle().load(Ordering::Acquire), None, Instant::now()));
    }
}
