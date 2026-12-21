//! Generation rate presets shared by persistence and the reader control.
pub const DEFAULT: u32 = 105;
pub const PRESETS: [u32; 6] = [90, 100, 105, 110, 125, 150];

pub fn valid(value: u32) -> bool { PRESETS.contains(&value) }

/// Phonon does not consume this setting, so changing it must not invalidate
/// its preparation request or its cached audio identity.
pub fn same_preparation(phonon: bool, previous: u32, current: u32) -> bool {
    phonon || previous == current
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_and_supported_presets_are_valid() {
        assert!(valid(DEFAULT));
        assert!(PRESETS.into_iter().all(valid));
        assert!(!valid(0));
        assert!(!valid(101));
    }
    #[test]
    fn phonon_preparation_is_independent_of_generation_speed() {
        assert!(same_preparation(true, 100, 150));
        assert!(same_preparation(false, 100, 100));
        assert!(!same_preparation(false, 100, 150));
    }
}
