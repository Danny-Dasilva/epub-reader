//! Offline prototype: playback-time sleep budget from source frames and speed.
//! This is deliberately not wired into the app or a platform audio clock.

/// Supported fixed rational rates; numerators divide 60 for exact arithmetic.
#[derive(Clone, Copy, Debug)]
pub enum Speed { Half, ThreeQuarters, Normal, FiveQuarters, ThreeHalves, Double }
impl Speed {
    fn frame_cost(self) -> u128 {
        match self {
            Self::Half => 120, Self::ThreeQuarters => 80, Self::Normal => 60,
            Self::FiveQuarters => 48, Self::ThreeHalves => 40, Self::Double => 30,
        }
    }
}

/// Units are 1/(sample_rate * 60) seconds, with an upward-rounded budget.
pub struct Budget { remaining: u128, last_frame: u64 }
impl Budget {
    pub fn new(sample_rate: u32, duration_ms: u64) -> Option<Self> {
        if sample_rate == 0 || duration_ms == 0 { return None; }
        let scaled = u128::from(duration_ms) * u128::from(sample_rate) * 60;
        Some(Self { remaining: scaled.div_ceil(1000), last_frame: 0 })
    }

    /// A speed change requires a reliable boundary sample at the old speed
    /// first. Missing or regressing clock reads must not consume time.
    pub fn observe(&mut self, frame: u64, speed: Speed) -> bool {
        let Some(delta) = frame.checked_sub(self.last_frame) else { return self.remaining == 0; };
        self.last_frame = frame;
        self.remaining = self.remaining.saturating_sub(u128::from(delta) * speed.frame_cost());
        self.remaining == 0
    }

    /// Before a seek, observe the last trustworthy old-epoch frame; the next
    /// stream starts its independent source frame counter at zero.
    pub fn new_epoch(&mut self) { self.last_frame = 0; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_of_playback_has_a_speed_dependent_source_duration() {
        for (speed, frames) in [(Speed::Half, 12_000), (Speed::ThreeQuarters, 18_000),
            (Speed::Normal, 24_000), (Speed::FiveQuarters, 30_000),
            (Speed::ThreeHalves, 36_000), (Speed::Double, 48_000)] {
            let mut budget = Budget::new(24_000, 1000).unwrap();
            assert!(!budget.observe(frames - 1, speed));
            assert!(budget.observe(frames, speed));
        }
    }

    #[test]
    fn changing_speed_preserves_elapsed_playback_time() {
        let mut budget = Budget::new(24_000, 2000).unwrap();
        assert!(!budget.observe(24_000, Speed::Normal));
        assert!(!budget.observe(71_999, Speed::Double));
        assert!(budget.observe(72_000, Speed::Double));
    }

    #[test]
    fn pause_regression_and_seek_do_not_consume_unobserved_frames() {
        let mut budget = Budget::new(24_000, 1000).unwrap();
        assert!(!budget.observe(12_000, Speed::Normal));
        assert!(!budget.observe(12_000, Speed::Normal)); // paused
        assert!(!budget.observe(100, Speed::Normal)); // stale read
        budget.new_epoch();
        assert!(!budget.observe(0, Speed::Double));
        assert!(budget.observe(24_000, Speed::Double));
    }

    #[test]
    fn fractional_frame_deadlines_round_up_and_invalid_inputs_fail() {
        let mut budget = Budget::new(1, 1).unwrap();
        assert!(!budget.observe(0, Speed::Double));
        assert!(budget.observe(1, Speed::Double));
        assert!(Budget::new(0, 1).is_none());
        assert!(Budget::new(1, 0).is_none());
    }
}
