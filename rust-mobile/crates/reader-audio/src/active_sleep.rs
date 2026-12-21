//! Monotonic active-playback sleep timer, matching the original reader's
//! time-while-playing semantics rather than the output's source-frame count.
//! Callers must submit applied transport transitions promptly and in order.
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode { Off, Timed(Duration), Chapter(usize) }

#[derive(Debug)]
pub struct ActiveSleep {
    mode: Mode,
    epoch: u64,
    pending: bool,
    last: Option<Duration>,
    running: bool,
}
impl Default for ActiveSleep {
    fn default() -> Self { Self { mode: Mode::Off, epoch: 0, pending: false, last: None, running: false } }
}
impl ActiveSleep {
    /// Start an output epoch; preserve only a deadline carried by navigation.
    pub fn begin(&mut self, now: Duration, running: bool) -> u64 {
        if !self.pending { self.mode = Mode::Off; }
        self.pending = false;
        self.epoch = self.epoch.wrapping_add(1);
        self.last = Some(now);
        self.running = running;
        self.epoch
    }
    /// Start at the request instant, not at the previous poll.
    pub fn after(&mut self, epoch: u64, now: Duration, running: bool, chapter: usize, duration: Duration) -> Result<(), &'static str> {
        if duration.is_zero() { return Err("duration must be positive"); }
        if !self.is_current(epoch) { return Err("stale epoch"); }
        self.observe(epoch, now, running, chapter)?;
        self.mode = Mode::Timed(duration); self.pending = false; Ok(())
    }
    pub fn at_chapter_end(&mut self, epoch: u64, now: Duration, running: bool, chapter: usize) -> Result<(), &'static str> {
        if !self.is_current(epoch) { return Err("stale epoch"); }
        self.observe(epoch, now, running, chapter)?;
        self.mode = Mode::Chapter(chapter); self.pending = false; Ok(())
    }
    pub fn cancel(&mut self) { self.mode = Mode::Off; self.pending = false; }
    pub fn remaining(&self) -> Option<Duration> {
        match self.mode { Mode::Timed(remaining) => Some(remaining), _ => None }
    }
    pub fn is_current(&self, epoch: u64) -> bool { self.epoch == epoch }
    pub fn is_pending(&self) -> bool { self.pending }
    /// A chapter timer selected while stopped follows the chapter from which
    /// playback actually begins. Running-session handoffs still expire when
    /// crossing the original chapter before this can be called.
    pub fn rebase_pending_chapter(&mut self, chapter: usize) {
        if self.pending && matches!(self.mode, Mode::Chapter(_)) { self.mode = Mode::Chapter(chapter); }
    }
    /// Account elapsed time since the previous sample using its applied play
    /// state; then record the new applied state. Old epochs are ignored.
    pub fn observe(&mut self, epoch: u64, now: Duration, running: bool, chapter: usize) -> Result<bool, &'static str> {
        if !self.is_current(epoch) { return Ok(false); }
        let last = self.last.ok_or("no active session")?;
        let delta = now.checked_sub(last).ok_or("clock regressed")?;
        let mut expired = false;
        if let Mode::Timed(remaining) = self.mode {
            if self.running {
                if delta >= remaining { self.mode = Mode::Off; expired = true; }
                else { self.mode = Mode::Timed(remaining - delta); }
            }
        }
        if matches!(self.mode, Mode::Chapter(initial) if initial != chapter) { self.mode = Mode::Off; expired = true; }
        self.last = Some(now); self.running = running;
        Ok(expired)
    }
    /// Account to navigation once, preserve the remaining deadline, and fence
    /// callbacks from the old session. Repeated pre-start handoffs consume no time.
    pub fn handoff(&mut self, now: Duration, chapter: usize) -> Result<bool, &'static str> {
        let expired = self.observe(self.epoch, now, false, chapter)?;
        self.epoch = self.epoch.wrapping_add(1);
        self.pending = self.mode != Mode::Off;
        self.last = Some(now); self.running = false;
        Ok(expired)
    }
    /// Manual navigation stops the old output and carries chapter sleep to
    /// the reader's new selection. Only a playback observation can cross an
    /// armed chapter boundary.
    pub fn handoff_to_selected_chapter(&mut self, now: Duration, chapter: usize) -> Result<bool, &'static str> {
        let previous = match self.mode {
            Mode::Chapter(target) => target,
            _ => chapter,
        };
        let expired = self.handoff(now, previous)?;
        self.rebase_pending_chapter(chapter);
        Ok(expired)
    }
    pub fn finish(&mut self, epoch: u64) -> bool {
        if !self.is_current(epoch) || self.last.is_none() { return false; }
        self.cancel(); self.last = None; self.running = false; true
    }
    pub fn stop(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.cancel(); self.last = None; self.running = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(n: u64) -> Duration { Duration::from_secs(n) }
    #[test]
    fn elapsed_timer_excludes_pause_and_expires_once() {
        let mut t = ActiveSleep::default(); let e = t.begin(s(0), true); t.after(e,s(0),true,0,s(10)).unwrap();
        assert!(!t.observe(e,s(4),false,0).unwrap()); assert_eq!(t.remaining(),Some(s(6)));
        assert!(!t.observe(e,s(100),true,0).unwrap()); assert_eq!(t.remaining(),Some(s(6)));
        assert!(!t.observe(e,s(105),true,0).unwrap());
        assert!(t.observe(e,s(106),true,0).unwrap()); assert!(!t.observe(e,s(107),true,0).unwrap());
    }
    #[test]
    fn cannot_arm_or_finish_without_a_session() {
        let mut t = ActiveSleep::default();
        assert!(t.after(0,s(1),true,0,s(2)).is_err());
        assert!(!t.finish(0));
        let epoch = t.begin(s(2), true);
        t.stop();
        assert!(t.after(epoch,s(3),true,0,s(2)).is_err());
    }
    #[test]
    fn arming_uses_the_request_time_not_the_previous_poll() {
        let mut t = ActiveSleep::default(); let e = t.begin(s(0), true);
        t.after(e,s(50),true,0,s(10)).unwrap();
        assert!(!t.observe(e,s(59),true,0).unwrap());
        assert!(t.observe(e,s(60),true,0).unwrap());
    }
    #[test]
    fn repeated_handoff_preserves_remaining_and_rejects_stale_callbacks() {
        let mut t=ActiveSleep::default(); let old=t.begin(s(0),true); t.after(old,s(0),true,0,s(10)).unwrap();
        assert!(!t.handoff(s(4),0).unwrap()); assert!(t.is_pending());
        assert!(!t.handoff(s(40),0).unwrap()); assert_eq!(t.remaining(),Some(s(6)));
        let new=t.begin(s(50),true); assert!(!t.observe(old,s(99),true,0).unwrap());
        assert!(!t.observe(new,s(55),true,0).unwrap()); assert!(t.observe(new,s(56),true,0).unwrap());
    }
    #[test]
    fn bad_clock_and_zero_duration_do_not_mutate_deadline() {
        let mut t=ActiveSleep::default(); let e=t.begin(s(5),true); t.after(e,s(5),true,0,s(10)).unwrap();
        assert!(t.observe(e,s(4),false,0).is_err()); assert!(t.after(e,s(5),true,0,Duration::ZERO).is_err());
        assert_eq!(t.remaining(),Some(s(10))); assert!(!t.observe(e,s(10),true,0).unwrap());
        assert_eq!(t.remaining(),Some(s(5)));
    }
    #[test]
    fn chapter_and_finish_are_epoch_fenced() {
        let mut t=ActiveSleep::default(); let old=t.begin(s(0),true); t.at_chapter_end(old,s(0),true,2).unwrap();
        assert!(!t.handoff(s(1),2).unwrap()); let new=t.begin(s(2),true);
        assert!(!t.finish(old)); assert!(t.observe(new,s(3),true,3).unwrap());
        assert!(!t.observe(new,s(4),true,3).unwrap()); assert!(t.finish(new));
    }
}
