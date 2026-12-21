//! Temporary compatibility guard until the sleep timer accounts for rate changes.
/// Timed sleep is measured in source frames, so it is wall-time-correct only at 1×.
pub fn speed_allowed(timed_sleep_armed: bool, requested_percent: u32) -> bool {
    !timed_sleep_armed || requested_percent == 100
}
/// Do not race a timer selection against an asynchronous speed change.
pub fn timer_change_allowed(speed_changing: bool) -> bool { !speed_changing }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_nonstandard_rate_only_for_timed_sleep() {
        assert!(speed_allowed(false, 200));
        assert!(speed_allowed(true, 100));
        assert!(!speed_allowed(true, 50));
        assert!(!speed_allowed(true, 125));
    }
    #[test]
    fn blocks_timer_mutation_while_speed_change_is_pending() {
        assert!(!timer_change_allowed(true));
        assert!(timer_change_allowed(false));
    }
}
