//! Paint-only fade for the currently presented word.
use std::time::{Duration, Instant};
pub const DURATION: Duration = Duration::from_millis(120);
/// Lowest opacity at which the word mark keeps its text legible in every theme.
pub const CONTRAST_FLOOR: f32 = 0.65;

/// Never fade text below its palette's contrast-safe floor. The deadline lives
/// in reader state, so recycled rows cannot restart a completed transition.
pub fn opacity(deadline: Option<Instant>, now: Instant, reduced_motion: bool, floor: f32) -> f32 {
    if reduced_motion { return 1.; }
    let remaining = deadline.map_or(0., |end| end.saturating_duration_since(now).as_secs_f32() / DURATION.as_secs_f32());
    (1. - 0.35 * remaining.clamp(0., 1.)).max(floor.clamp(0., 1.))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fade_has_deadline_and_respects_reduced_motion_and_contrast_floor() {
        let now = Instant::now(); let end = now + DURATION;
        assert!((opacity(Some(end), now, false, 0.65) - 0.65).abs() < 0.001);
        assert!(opacity(Some(end), now + Duration::from_millis(60), false, 0.65) > 0.8);
        assert_eq!(opacity(Some(end), end, false, 0.65), 1.);
        assert_eq!(opacity(Some(end), now, true, 0.65), 1.);
        assert_eq!(opacity(Some(end), now, false, 1.), 1.);
        assert_eq!(opacity(None, now, false, 0.65), 1.);
    }
}
