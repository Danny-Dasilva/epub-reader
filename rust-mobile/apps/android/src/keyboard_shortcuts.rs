//! Web reader shortcuts, restricted to the unobstructed reading surface.

#[derive(Debug, PartialEq, Eq)]
pub enum Shortcut {
    TogglePlayback,
    SkipBack,
    SkipForward,
    PreviousSentence,
    NextSentence,
    Slower,
    Faster,
    ToggleMute,
    CycleTheme,
}

pub fn resolve(key: &str, shift: bool, modified: bool, reader_active: bool, control_focused: bool) -> Option<Shortcut> {
    if !reader_active || modified {
        return None;
    }
    match key {
        " " | "space" if !control_focused => Some(Shortcut::TogglePlayback),
        "left" if !control_focused => Some(Shortcut::SkipBack),
        "right" if !control_focused => Some(Shortcut::SkipForward),
        "up" if !control_focused => Some(Shortcut::PreviousSentence),
        "down" if !control_focused => Some(Shortcut::NextSentence),
        "[" if !shift => Some(Shortcut::Slower),
        "]" if !shift => Some(Shortcut::Faster),
        "m" | "M" => Some(Shortcut::ToggleMute),
        "t" | "T" => Some(Shortcut::CycleTheme),
        _ => None,
    }
}

pub fn step_speed(current: u32, forward: bool) -> Option<u32> {
    const SPEEDS: [u32; 6] = [50, 75, 100, 125, 150, 200];
    let index = SPEEDS.iter().position(|speed| *speed == current)?;
    let next = if forward { index.checked_add(1)? } else { index.checked_sub(1)? };
    SPEEDS.get(next).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_android_and_web_reader_keys() {
        assert_eq!(resolve(" ", false, false, true, false), Some(Shortcut::TogglePlayback));
        assert_eq!(resolve("space", false, false, true, false), Some(Shortcut::TogglePlayback));
        assert_eq!(resolve("down", false, false, true, false), Some(Shortcut::NextSentence));
        assert_eq!(resolve("left", false, false, true, false), Some(Shortcut::SkipBack));
        assert_eq!(resolve("T", true, false, true, false), Some(Shortcut::CycleTheme));
        assert_eq!(resolve("[", false, false, true, false), Some(Shortcut::Slower));
    }

    #[test]
    fn leaves_text_entry_modifiers_and_other_keys_alone() {
        assert_eq!(resolve("m", false, false, false, true), None);
        assert_eq!(resolve("m", false, true, true, false), None);
        assert_eq!(resolve("[", true, false, true, false), None);
        assert_eq!(resolve("escape", false, false, true, false), None);
    }

    #[test]
    fn focused_reader_controls_keep_navigation_and_allow_utility_shortcuts() {
        for key in ["space", "left", "right", "up", "down"] {
            assert_eq!(resolve(key, false, false, true, true), None);
        }
        assert_eq!(resolve("]", false, false, true, true), Some(Shortcut::Faster));
        assert_eq!(resolve("m", false, false, true, true), Some(Shortcut::ToggleMute));
        assert_eq!(resolve("T", true, false, true, true), Some(Shortcut::CycleTheme));
    }

    #[test]
    fn speed_changes_stay_within_supported_presets() {
        assert_eq!(step_speed(100, true), Some(125));
        assert_eq!(step_speed(100, false), Some(75));
        assert_eq!(step_speed(50, false), None);
        assert_eq!(step_speed(200, true), None);
        assert_eq!(step_speed(101, true), None);
    }
}
