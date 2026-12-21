//! Host harness for the same state transition used by the Android clock poll.
#[path = "../src/active_sleep_control.rs"]
mod active_sleep_control;
#[path = "../src/sleep_control.rs"]
mod sleep_control;

#[cfg(test)]
mod tests {
    use super::{active_sleep_control::Preset, sleep_control::{SleepPreset, SleepState}};
    use std::time::Duration;

    #[test]
    fn expiry_does_not_require_audio_position_and_fences_stale_jobs() {
        let mut state = SleepState::default();
        let legacy = state.timer.begin();
        state.active_epoch = state.active.begin(2);
        let active = state.active_epoch;
        assert!(state.active.bind_job(active, 9));
        state.active.set_with_durations(Preset::Minutes15, active, 9, 100, 2,
            Duration::from_secs(5), Duration::from_secs(10), |_| Ok(())).unwrap();
        state.preset = SleepPreset::Minutes15;
        assert_eq!(state.poll_active(legacy, 9, None, None, true), None);
        assert_eq!(state.poll_active(legacy, 10, Some(5100), None, true), None);
        assert_eq!(state.poll_active(legacy.wrapping_add(1), 9, Some(5100), None, true), None);
        assert_eq!(state.poll_active(legacy, 9, Some(5100), None, false), None);
        assert_eq!(state.preset, SleepPreset::Minutes15);
        assert_eq!(state.poll_active(legacy, 9, Some(5099), None, true), None);
        assert_eq!(state.poll_active(legacy, 9, Some(5100), None, true), Some(1));
        assert_eq!(state.preset, SleepPreset::Off);
        assert_eq!(state.poll_active(legacy, 9, Some(5200), None, true), None);
    }
}
