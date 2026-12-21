//! Map a slider position to the web reader's five-percent volume steps.
pub fn volume_at_fraction(fraction: f32) -> Option<u32> {
    if !fraction.is_finite() { return None; }
    Some(((fraction.clamp(0., 1.) * 20.).round() as u32) * 5)
}

/// Map an accessibility slider value, expressed as a percentage, to the
/// same steps as touch. Clamp before narrowing to avoid overflowing f32.
pub fn volume_at_accessible_value(value: f64) -> Option<u32> {
    if !value.is_finite() { return None; }
    volume_at_fraction((value.clamp(0., 100.) / 100.) as f32)
}

/// Match the web volume slider's keyboard increments and endpoints.
pub fn keyboard_target(key: &str, level: u32) -> Option<u32> {
    // Older native preferences can contain values between slider steps.
    let level = ((level.min(100) + 2) / 5) * 5;
    match key {
        "right" | "up" => Some((level + 5).min(100)),
        "left" | "down" => Some(level.saturating_sub(5)),
        "pageup" => Some((level + 10).min(100)),
        "pagedown" => Some(level.saturating_sub(10)),
        "home" => Some(0),
        "end" => Some(100),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clamps_and_rounds_to_web_volume_steps() {
        assert_eq!(volume_at_fraction(-1.), Some(0));
        assert_eq!(volume_at_fraction(0.024), Some(0));
        assert_eq!(volume_at_fraction(0.026), Some(5));
        assert_eq!(volume_at_fraction(0.73), Some(75));
        assert_eq!(volume_at_fraction(2.), Some(100));
        assert_eq!(volume_at_fraction(f32::NAN), None);
        assert_eq!(volume_at_fraction(f32::INFINITY), None);
    }
    #[test]
    fn accessible_percentage_uses_touch_steps_and_rejects_invalid_values() {
        assert_eq!(volume_at_accessible_value(72.6), Some(75));
        assert_eq!(volume_at_accessible_value(-5.), Some(0));
        assert_eq!(volume_at_accessible_value(f64::MAX), Some(100));
        assert_eq!(volume_at_accessible_value(f64::NAN), None);
        assert_eq!(volume_at_accessible_value(f64::INFINITY), None);
    }
    #[test]
    fn keyboard_matches_the_web_range_and_clamps_at_both_ends() {
        assert_eq!(keyboard_target("right", 40), Some(45));
        assert_eq!(keyboard_target("up", 45), Some(50));
        assert_eq!(keyboard_target("left", 50), Some(45));
        assert_eq!(keyboard_target("down", 45), Some(40));
        assert_eq!(keyboard_target("pageup", 40), Some(50));
        assert_eq!(keyboard_target("pagedown", 50), Some(40));
        assert_eq!(keyboard_target("end", 40), Some(100));
        assert_eq!(keyboard_target("home", 100), Some(0));
        assert_eq!(keyboard_target("up", 98), Some(100));
        assert_eq!(keyboard_target("pagedown", 4), Some(0));
        assert_eq!(keyboard_target("up", 42), Some(45));
        assert_eq!(keyboard_target("escape", 40), None);
    }
}
