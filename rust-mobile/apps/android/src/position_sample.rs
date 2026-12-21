//! Distinguish a failed output-clock read from an observed zero frame.

pub fn from_bridge<E>(result: Result<i64, E>) -> Option<u64> {
    result.ok().and_then(|frame| u64::try_from(frame).ok())
}

pub fn pause_from_bridge<E>(result: Result<bool, E>) -> Option<bool> {
    result.ok()
}

/// A tracker update needs both a real output position and a real pause state.
/// Treat either bridge failure as a missed observation, not a fabricated
/// frame zero or an unpaused transition.
pub fn tracker_sample(frame: Option<u64>, paused: Option<bool>) -> Option<(u64, bool)> {
    frame.zip(paused)
}

/// Only the pre-output timeline can use the initial position while the job
/// has no audio clock yet. An unavailable clock after registration must not
/// erase a currently rendered word or be counted as stalled audio at zero.
pub fn ui_sample(frame: Option<u64>, paused: Option<bool>, output_registered: bool,
    startup_paused: bool) -> Option<(u64, bool)> {
    if frame.is_none() && !output_registered {
        return Some((0, startup_paused));
    }
    tracker_sample(frame, paused)
}

#[cfg(test)]
#[path = "../../../crates/reader-audio/src/sleep.rs"]
mod sleep_for_test;

#[cfg(test)]
mod tests {
    use super::{from_bridge, pause_from_bridge, tracker_sample, ui_sample};

    #[test]
    fn unavailable_job_clock_only_uses_zero_before_any_output() {
        assert_eq!(ui_sample(None, Some(false), false, true), Some((0, true)));
        assert_eq!(ui_sample(None, None, false, false), Some((0, false)));
        assert_eq!(ui_sample(None, Some(true), true, false), None);
        assert_eq!(ui_sample(Some(40), None, true, false), None);
        assert_eq!(ui_sample(Some(40), Some(true), true, false), Some((40, true)));
    }

    #[test]
    fn failed_poll_preserves_visible_word_but_real_zero_clears_it() {
        let mut visible = Some("current");
        let apply = |visible: &mut Option<&str>, sample: Option<u64>| {
            if let Some(frame) = sample {
                *visible = (100..200).contains(&frame).then_some("current");
            }
        };
        apply(&mut visible, from_bridge::<()>(Err(())));
        assert_eq!(visible, Some("current"));
        apply(&mut visible, from_bridge::<()>(Ok(0)));
        assert_eq!(visible, None);
        apply(&mut visible, from_bridge::<()>(Ok(120)));
        assert_eq!(visible, Some("current"));
        apply(&mut visible, from_bridge::<()>(Ok(-1)));
        assert_eq!(visible, Some("current"));
    }

    #[test]
    fn failed_pause_poll_is_not_reported_as_playing() {
        let mut paused = true;
        if let Some(value) = pause_from_bridge::<()>(Err(())) {
            paused = value;
        }
        assert!(paused);
        if let Some(value) = pause_from_bridge::<()>(Ok(false)) {
            paused = value;
        }
        assert!(!paused);
    }

    #[test]
    fn failed_tracker_samples_do_not_fabricate_progress_or_pause_transitions() {
        let mut timer = super::sleep_for_test::EpochTimer::default();
        let epoch = timer.begin();
        timer.after(100, 1_000, 100).unwrap();
        let mut last_paused = false;
        let mut last_frame = 100;
        let mut pause_saves = 0;
        let mut expired = false;
        let mut apply = |sample| {
            if let Some((frame, paused)) = sample {
                last_frame = frame;
                if paused && !last_paused { pause_saves += 1; }
                last_paused = paused;
                timer.observe(epoch, frame);
                expired |= timer.tick(epoch, frame, 0);
            }
        };
        apply(tracker_sample(Some(120), Some(true)));
        apply(tracker_sample(None, Some(false)));
        apply(tracker_sample(Some(180), None));
        apply(tracker_sample(Some(120), Some(true)));
        drop(apply);
        assert_eq!(last_frame, 120);
        assert_eq!(pause_saves, 1);
        assert!(!expired);
        assert_eq!(timer.latest_frame(), 120);
        // The next complete observation still advances and expires normally.
        let (frame, _) = tracker_sample(Some(200), Some(false)).unwrap();
        timer.observe(epoch, frame);
        assert!(timer.tick(epoch, frame, 0));
    }
}
