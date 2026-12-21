//! Sleep timer driven by presented audio frames instead of wall time.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Off,
    AtFrame(u64),
    Chapter(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SleepTimer {
    mode: Mode,
}

impl Default for SleepTimer {
    fn default() -> Self {
        Self { mode: Mode::Off }
    }
}

impl SleepTimer {
    /// Start a playback-time countdown. `frame` must be the presented frame in
    /// the current stream epoch; pauses therefore do not consume the timer.
    pub fn after(
        &mut self,
        frame: u64,
        sample_rate: u32,
        duration_ms: u64,
    ) -> Result<(), &'static str> {
        if sample_rate == 0 || duration_ms == 0 {
            return Err("sample rate and duration must be positive");
        }
        let delta = (duration_ms as u128)
            .checked_mul(sample_rate as u128)
            .ok_or("timer too long")?
            .div_ceil(1000);
        let delta = u64::try_from(delta).map_err(|_| "timer too long")?;
        self.mode = Mode::AtFrame(frame.checked_add(delta).ok_or("timer too long")?);
        Ok(())
    }

    pub fn at_chapter_end(&mut self, chapter: usize) {
        self.mode = Mode::Chapter(chapter);
    }
    pub fn cancel(&mut self) {
        self.mode = Mode::Off;
    }
    pub fn is_active(&self) -> bool {
        self.mode != Mode::Off
    }

    /// Move a countdown to a new sample-clock epoch, preserving its remaining
    /// presented frames. A chapter deadline stays tied to its original chapter.
    /// Returns true if the old deadline was already reached or the selected
    /// chapter has crossed an end-of-chapter deadline.
    pub fn handoff(&mut self, old_frame: u64, new_chapter: usize) -> bool {
        if self.tick(old_frame, new_chapter) {
            return true;
        }
        if let Mode::AtFrame(end) = self.mode {
            // tick() established end > old_frame, so subtraction is safe.
            self.mode = Mode::AtFrame(end - old_frame);
        }
        false
    }

    /// Returns true only once. The caller pauses playback and updates UI.
    pub fn tick(&mut self, frame: u64, chapter: usize) -> bool {
        let expired = match self.mode {
            Mode::Off => false,
            Mode::AtFrame(end) => frame >= end,
            Mode::Chapter(start) => chapter != start,
        };
        if expired {
            self.cancel();
        }
        expired
    }
}

/// Generation-fenced timer state for output streams that restart their frame
/// clocks on navigation. Callers synchronize access with their session state.
#[derive(Debug, Default)]
pub struct EpochTimer {
    timer: SleepTimer,
    epoch: u64,
    pending: bool,
    latest_frame: u64,
}

impl EpochTimer {
    /// Cancel a deadline without invalidating the current playback session.
    pub fn cancel(&mut self) {
        self.timer.cancel();
        self.pending = false;
    }
    pub fn after(&mut self, frame: u64, rate: u32, duration_ms: u64) -> Result<(), &'static str> {
        self.timer.after(frame, rate, duration_ms)?;
        self.pending = false;
        Ok(())
    }
    pub fn at_chapter_end(&mut self, chapter: usize) {
        self.timer.at_chapter_end(chapter);
        self.pending = false;
    }
    pub fn stop(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.timer.cancel();
        self.pending = false;
        self.latest_frame = 0;
    }
    /// Select a new position. `old_frame` belongs to the old stream. Repeated
    /// selections before the next stream starts must not subtract it twice.
    pub fn handoff(&mut self, old_frame: u64, chapter: usize) -> bool {
        let frame = if self.pending { 0 } else { old_frame };
        let expired = self.timer.handoff(frame, chapter);
        self.epoch = self.epoch.wrapping_add(1);
        self.pending = self.timer.is_active();
        self.latest_frame = 0;
        expired
    }
    pub fn is_pending(&self) -> bool {
        self.pending
    }
    pub fn is_current(&self, epoch: u64) -> bool {
        self.epoch == epoch
    }
    /// Record a presented-frame sample from the active session only.
    pub fn observe(&mut self, epoch: u64, frame: u64) -> bool {
        if !self.is_current(epoch) {
            return false;
        }
        self.latest_frame = self.latest_frame.max(frame);
        true
    }
    pub fn latest_frame(&self) -> u64 {
        self.latest_frame
    }
    pub fn begin(&mut self) -> u64 {
        if !self.pending {
            self.timer.cancel();
        }
        self.pending = false;
        self.latest_frame = 0;
        self.epoch = self.epoch.wrapping_add(1);
        self.epoch
    }
    pub fn tick(&mut self, epoch: u64, frame: u64, chapter: usize) -> bool {
        epoch == self.epoch && self.timer.tick(frame, chapter)
    }
    pub fn finish(&mut self, epoch: u64) -> bool {
        if epoch != self.epoch {
            return false;
        }
        self.timer.cancel();
        self.pending = false;
        self.latest_frame = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expires_once_on_presented_frames_not_elapsed_wall_time() {
        let mut timer = SleepTimer::default();
        timer.after(100, 24_000, 1000).unwrap();
        assert!(!timer.tick(100, 0)); // no frame advancement while paused
        assert!(!timer.tick(24_099, 0));
        assert!(timer.tick(24_100, 0));
        assert!(!timer.tick(24_101, 0));
    }
    #[test]
    fn chapter_transition_and_cancel() {
        let mut timer = SleepTimer::default();
        timer.at_chapter_end(2);
        assert!(!timer.tick(100, 2));
        assert!(timer.tick(101, 3));
        timer.at_chapter_end(3);
        timer.cancel();
        assert!(!timer.tick(102, 4));
    }
    #[test]
    fn rejects_invalid_and_overflowing_durations() {
        let mut timer = SleepTimer::default();
        assert!(timer.after(0, 0, 10).is_err());
        assert!(timer.after(u64::MAX, 24_000, 1).is_err());
        assert!(!timer.is_active());
    }
    #[test]
    fn handoff_preserves_remaining_frames_and_expires_once() {
        let mut timer = SleepTimer::default();
        timer.after(100, 24_000, 1000).unwrap();
        assert!(!timer.handoff(6100, 0));
        assert!(!timer.tick(17_999, 0));
        assert!(timer.tick(18_000, 0));
        assert!(!timer.tick(18_001, 0));
    }
    #[test]
    fn handoff_expires_reached_and_crossed_chapter_deadlines() {
        let mut timer = SleepTimer::default();
        timer.after(0, 24_000, 1000).unwrap();
        assert!(timer.handoff(24_000, 0));
        assert!(!timer.is_active());
        timer.at_chapter_end(3);
        assert!(!timer.handoff(0, 3));
        assert!(timer.handoff(0, 4));
        assert!(!timer.is_active());
    }
    #[test]
    fn epoch_handoff_fences_old_trackers_and_repeated_selections() {
        let mut timer = EpochTimer::default();
        let first = timer.begin();
        timer.after(100, 24_000, 1000).unwrap();
        assert!(!timer.handoff(6100, 1));
        assert!(!timer.tick(first, u64::MAX, 1));
        // The old track may still report its previous position before the
        // second selection; it must not be subtracted a second time.
        assert!(timer.is_pending());
        assert!(!timer.handoff(6100, 1));
        let next = timer.begin();
        assert!(!timer.finish(first));
        assert!(!timer.tick(next, 17_999, 1));
        assert!(timer.tick(next, 18_000, 1));
        assert!(!timer.tick(next, 18_001, 1));
    }
    #[test]
    fn chapter_handoff_retains_original_deadline_and_stop_invalidates() {
        let mut timer = EpochTimer::default();
        let old = timer.begin();
        timer.at_chapter_end(2);
        assert!(!timer.handoff(10, 2));
        let current = timer.begin();
        assert!(!timer.tick(old, 0, 3));
        assert!(timer.tick(current, 1, 3));
        timer.at_chapter_end(4);
        assert!(timer.handoff(0, 5));
        timer.stop();
        assert!(!timer.tick(current, u64::MAX, 99));
    }
    #[test]
    fn cancel_and_reset_during_session_keep_the_same_tracker_valid() {
        let mut timer = EpochTimer::default();
        let session = timer.begin();
        timer.after(0, 24_000, 1000).unwrap();
        timer.cancel();
        assert!(!timer.tick(session, 50_000, 0));
        timer.after(50_000, 24_000, 1000).unwrap();
        assert!(!timer.tick(session, 73_999, 0));
        assert!(timer.tick(session, 74_000, 0));
    }
    #[test]
    fn delayed_old_tracker_cannot_expire_a_new_session() {
        use std::sync::{Arc, Barrier, Mutex};
        let timer = Arc::new(Mutex::new(EpochTimer::default()));
        let old = {
            let mut timer = timer.lock().unwrap();
            let epoch = timer.begin();
            timer.after(0, 24_000, 1000).unwrap();
            epoch
        };
        let barrier = Arc::new(Barrier::new(2));
        let worker_timer = timer.clone();
        let worker_barrier = barrier.clone();
        let delayed = std::thread::spawn(move || {
            worker_barrier.wait();
            worker_timer.lock().unwrap().tick(old, 24_000, 0)
        });
        let next = {
            let mut timer = timer.lock().unwrap();
            assert!(!timer.handoff(6000, 0));
            timer.begin()
        };
        barrier.wait();
        assert!(!delayed.join().unwrap());
        let mut timer = timer.lock().unwrap();
        assert!(!timer.tick(next, 17_999, 0));
        assert!(timer.tick(next, 18_000, 0));
    }
    #[test]
    fn stale_samples_cannot_advance_a_new_epoch_snapshot() {
        let mut timer = EpochTimer::default();
        let old = timer.begin();
        assert!(timer.observe(old, 100));
        assert!(timer.observe(old, 80));
        assert_eq!(timer.latest_frame(), 100);
        assert!(!timer.handoff(timer.latest_frame(), 0));
        let current = timer.begin();
        assert!(!timer.observe(old, 9_999));
        assert_eq!(timer.latest_frame(), 0);
        assert!(timer.observe(current, 20));
        assert_eq!(timer.latest_frame(), 20);
    }
}
