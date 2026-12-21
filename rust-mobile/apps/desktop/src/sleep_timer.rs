//! Monotonic listening-time countdown for the desktop transport.
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct SleepTimer {
    remaining: Option<Duration>,
    last: Option<Instant>,
    running: bool,
}

impl SleepTimer {
    pub fn start(&mut self, duration: Duration, now: Instant, running: bool) {
        self.remaining = (!duration.is_zero()).then_some(duration);
        self.last = Some(now);
        self.running = running;
    }

    pub fn cancel(&mut self) {
        self.remaining = None;
        self.last = None;
        self.running = false;
    }

    /// Account for the previous transport state, then install the new state.
    /// Returns true exactly once when an armed timer expires.
    pub fn observe(&mut self, now: Instant, running: bool) -> bool {
        let Some(remaining) = self.remaining else { return false; };
        let elapsed = self.last.and_then(|last| now.checked_duration_since(last)).unwrap_or_default();
        if self.running && elapsed >= remaining {
            self.cancel();
            return true;
        }
        if self.running { self.remaining = Some(remaining - elapsed); }
        self.last = Some(now);
        self.running = running;
        false
    }

    pub fn seconds(&self) -> Option<u64> {
        self.remaining.map(|remaining| remaining.as_secs().saturating_add(u64::from(remaining.subsec_nanos() > 0)))
    }
}

pub fn format_seconds(seconds: u64) -> String {
    let hours = seconds / 3600;
    if hours > 0 { format!("{hours}:{:02}:{:02}", seconds / 60 % 60, seconds % 60) }
    else { format!("{}:{:02}", seconds / 60, seconds % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_excludes_paused_intervals_and_expires_once() {
        let now = Instant::now();
        let mut timer = SleepTimer::default();
        timer.start(Duration::from_secs(10), now, true);
        assert!(!timer.observe(now + Duration::from_secs(4), false));
        assert_eq!(timer.seconds(), Some(6));
        assert!(!timer.observe(now + Duration::from_secs(100), true));
        assert!(!timer.observe(now + Duration::from_secs(105), true));
        assert!(timer.observe(now + Duration::from_secs(106), true));
        assert_eq!(timer.seconds(), None);
        assert!(!timer.observe(now + Duration::from_secs(107), true));
    }

    #[test]
    fn restarting_and_cancelling_replace_the_previous_deadline() {
        let now = Instant::now();
        let mut timer = SleepTimer::default();
        timer.start(Duration::from_secs(3), now, true);
        timer.start(Duration::from_secs(60), now + Duration::from_secs(2), false);
        assert!(!timer.observe(now + Duration::from_secs(100), true));
        assert_eq!(timer.seconds(), Some(60));
        timer.cancel();
        assert!(!timer.observe(now + Duration::from_secs(200), true));
        assert_eq!(format_seconds(3600), "1:00:00");
        assert_eq!(format_seconds(61), "1:01");
    }
}
