//! Atomic installer snapshots with an optional percentage.
#[derive(Debug, PartialEq, Eq)]
pub struct InstallProgress { pub message: String, pub percent: Option<u8> }

pub const TIMING_READY_RESTART: &str = "Word-timing model ready. Restart playback to use it.";
pub const SKY_CANCELLED: &str = "Sky setup cancelled.";
pub const DOWNLOAD_CANCELLED: &str = "Download cancelled.";
pub const RESERVATION_FAILED: &str = "Could not reserve model installation.";
pub const FAILURE_PREFIX: &str = "Model installation failed: ";
const SKY_WITH_TIMING: &str = "Sky installed. Word-timing model is already installed.";
const SKY_NEEDS_TIMING: &str = "Sky installed. Download the word-timing model to enable word highlighting.";
const TIMING_READY: &str = "Word-timing model ready.";
const VOICE_READY: &str = "Voice ready for offline playback.";

/// Accessibility nodes can outlive the settings sheet that created them.
pub fn settings_action_allowed(open: bool, current_generation: u64, captured_generation: u64,
    installing: bool, current_revision: u64, captured_revision: u64) -> bool {
    open && current_generation == captured_generation && !installing && current_revision == captured_revision
}
/// A retained cancellation action must never cancel a later installation.
pub fn cancel_action_allowed(installing: bool, cancelling: bool, current_revision: u64, captured_revision: u64) -> bool {
    installing && !cancelling && current_revision == captured_revision
}

/// A notice can outlive the audio session that needed a restart.
pub fn display_message(message: &str, restart_needed: bool) -> &str {
    if message == TIMING_READY_RESTART && !restart_needed {
        TIMING_READY
    } else { message }
}

/// Avoid repeating the word-timing explanation when the reader already shows
/// the actionable warning, while preserving the complete installer message in settings.
pub fn reader_display_message(message: &str, restart_needed: bool, timing_warning_shown: bool) -> &str {
    if timing_warning_shown && matches!(message, SKY_WITH_TIMING | SKY_NEEDS_TIMING) {
        "Sky installed."
    } else {
        display_message(message, restart_needed)
    }
}

pub fn success_message(sky: bool, aligner_only: bool, timing_files_installed: bool) -> &'static str {
    if aligner_only {
        TIMING_READY
    } else if sky {
        if timing_files_installed { SKY_WITH_TIMING } else { SKY_NEEDS_TIMING }
    } else {
        VOICE_READY
    }
}

pub fn landscape_result_summary(message: &str) -> &str {
    match message {
        SKY_WITH_TIMING | SKY_NEEDS_TIMING => "Sky installed",
        SKY_CANCELLED | DOWNLOAD_CANCELLED => message.trim_end_matches('.'),
        TIMING_READY | TIMING_READY_RESTART => "Word timing ready",
        VOICE_READY => "Voice ready offline",
        RESERVATION_FAILED => "Could not start install",
        _ if message.starts_with(FAILURE_PREFIX) => "Model install failed",
        _ => message,
    }
}

pub fn parse(value: &str) -> Option<InstallProgress> {
    let (percent, message) = value.split_once('\n')?;
    if message.is_empty() { return None; }
    let percent = match percent.parse::<i16>().ok()? {
        -1 => None,
        value @ 0..=100 => Some(value as u8),
        _ => return None,
    };
    Some(InstallProgress { message: message.into(), percent })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_only_valid_atomic_file_snapshots() {
        assert_eq!(parse("25\nDownloading model · 25% of this file"), Some(InstallProgress {
            message: "Downloading model · 25% of this file".into(), percent: Some(25) }));
        assert_eq!(parse("-1\nPreparing model…").unwrap().percent, None);
        for value in ["101\nfile", "-2\nfile", "x\nfile", "50\n", "50"] {
            assert_eq!(parse(value), None);
        }
    }
    #[test]
    fn success_identifies_the_installed_component() {
        assert_eq!(success_message(true, false, true), SKY_WITH_TIMING);
        assert_eq!(success_message(true, false, false), SKY_NEEDS_TIMING);
        assert_eq!(success_message(false, true, true), "Word-timing model ready.");
        assert_eq!(success_message(false, false, false), "Voice ready for offline playback.");
    }
    #[test]
    fn restart_notice_expires_with_its_session_without_erasing_other_messages() {
        assert_eq!(display_message(TIMING_READY_RESTART, true), TIMING_READY_RESTART);
        assert_eq!(display_message(TIMING_READY_RESTART, false), "Word-timing model ready.");
        assert_eq!(display_message("Downloading…", false), "Downloading…");
    }
    #[test]
    fn reader_shortens_only_redundant_sky_success() {
        for sky in [SKY_WITH_TIMING, SKY_NEEDS_TIMING] {
            assert_eq!(reader_display_message(sky, false, true), "Sky installed.");
            assert_eq!(reader_display_message(sky, false, false), sky);
        }
        assert_eq!(reader_display_message("Model installation failed", false, true), "Model installation failed");
        assert_eq!(reader_display_message(TIMING_READY_RESTART, true, true), TIMING_READY_RESTART);
    }
    #[test]
    fn short_landscape_shows_results_that_fit_beside_dismiss() {
        assert_eq!(landscape_result_summary(SKY_WITH_TIMING), "Sky installed");
        assert_eq!(landscape_result_summary(SKY_NEEDS_TIMING), "Sky installed");
        assert_eq!(landscape_result_summary(SKY_CANCELLED), "Sky setup cancelled");
        assert_eq!(landscape_result_summary(DOWNLOAD_CANCELLED), "Download cancelled");
        assert_eq!(landscape_result_summary(TIMING_READY_RESTART), "Word timing ready");
        assert_eq!(landscape_result_summary(VOICE_READY), "Voice ready offline");
        assert_eq!(landscape_result_summary(RESERVATION_FAILED), "Could not start install");
        assert_eq!(landscape_result_summary("Model installation failed: Disk full"), "Model install failed");
        assert_eq!(landscape_result_summary("Other notice"), "Other notice");
    }
    #[test]
    fn stale_settings_and_install_actions_are_rejected() {
        assert!(settings_action_allowed(true, 3, 3, false, 8, 8));
        assert!(!settings_action_allowed(false, 3, 3, false, 8, 8));
        assert!(!settings_action_allowed(true, 4, 3, false, 8, 8));
        assert!(!settings_action_allowed(true, 3, 3, true, 8, 8));
        assert!(!settings_action_allowed(true, 3, 3, false, 9, 8));
        assert!(cancel_action_allowed(true, false, 9, 9));
        assert!(!cancel_action_allowed(false, false, 9, 9));
        assert!(!cancel_action_allowed(true, true, 9, 9));
        assert!(!cancel_action_allowed(true, false, 10, 9));
    }
}
